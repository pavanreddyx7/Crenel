package main

import (
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"strings"
	"testing"
	"time"
)

func TestCAGenerationAndLeafCert(t *testing.T) {
	ca, err := loadOrCreateCA(t.TempDir())
	if err != nil {
		t.Fatalf("loadOrCreateCA: %v", err)
	}
	c1, err := ca.CertForHost("juice.local:3000")
	if err != nil {
		t.Fatalf("CertForHost: %v", err)
	}
	c2, err := ca.CertForHost("juice.local:3000")
	if err != nil {
		t.Fatalf("CertForHost cached: %v", err)
	}
	if c1 != c2 {
		t.Fatal("expected leaf cert cache hit")
	}
}

func TestProxyCaptureInterceptAndRepeater(t *testing.T) {
	target := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		fmt.Fprintf(w, `{"path":"%s","hdr":"%s"}`, r.URL.Path, r.Header.Get("X-Test"))
	}))
	defer target.Close()

	ca, err := loadOrCreateCA(t.TempDir())
	if err != nil {
		t.Fatalf("ca: %v", err)
	}
	proxy := newProxyEngine("127.0.0.1:0", ca, defaultScopePolicy())
	if err := proxy.Start(); err != nil {
		t.Fatalf("proxy start: %v", err)
	}
	defer proxy.Close()

	proxyURL, _ := url.Parse("http://" + proxy.Addr())
	client := &http.Client{Transport: &http.Transport{Proxy: http.ProxyURL(proxyURL)}, Timeout: 5 * time.Second}

	resp, err := client.Get(target.URL + "/hello")
	if err != nil {
		t.Fatalf("proxied GET: %v", err)
	}
	body, _ := io.ReadAll(resp.Body)
	resp.Body.Close()
	if !strings.Contains(string(body), "/hello") {
		t.Fatalf("unexpected body: %s", body)
	}
	if hist := proxy.ListHistory("", "", 0, true); len(hist) != 1 {
		t.Fatalf("expected 1 history item, got %d", len(hist))
	}

	// Intercept pause + edit header + forward
	proxy.SetIntercept(true)
	done := make(chan string, 1)
	go func() {
		r, err := client.Get(target.URL + "/paused")
		if err != nil {
			done <- "ERR:" + err.Error()
			return
		}
		b, _ := io.ReadAll(r.Body)
		r.Body.Close()
		done <- string(b)
	}()

	var item InterceptItem
	for range 50 {
		if list := proxy.ListIntercepts(); len(list) > 0 {
			item = list[0]
			break
		}
		time.Sleep(15 * time.Millisecond)
	}
	if item.ID == "" {
		t.Fatal("expected request to pause in intercept queue")
	}
	edited := strings.Replace(item.RawRequest, "\r\n\r\n", "\r\nX-Test: modified\r\n\r\n", 1)
	if !proxy.DecideIntercept(item.ID, InterceptDecision{Action: "forward", RawRequest: edited}) {
		t.Fatal("DecideIntercept returned false")
	}
	if got := <-done; !strings.Contains(got, `"hdr":"modified"`) {
		t.Fatalf("expected modified header, got %s", got)
	}
	proxy.SetIntercept(false)

	// Repeater send
	tu, _ := url.Parse(target.URL)
	rawReq := fmt.Sprintf("GET /repeat HTTP/1.1\r\nHost: %s\r\nX-Test: rep\r\n\r\n", tu.Host)
	msg, err := proxy.SendRepeater("http", tu.Host, rawReq)
	if err != nil {
		t.Fatalf("SendRepeater: %v", err)
	}
	if msg.Status != 200 || !strings.Contains(msg.RawResp, `"hdr":"rep"`) {
		t.Fatalf("unexpected repeater resp: %+v", msg)
	}

	// Scope blocks external domain
	if _, err := proxy.SendRepeater("https", "example.com", "GET / HTTP/1.1\r\nHost: example.com\r\n\r\n"); err == nil {
		t.Fatal("expected out-of-scope repeater request to be blocked")
	}
}

func TestToolDiscoveryAndScopeGate(t *testing.T) {
	tr := newToolRunner()
	tools := tr.ListTools()
	if len(tools) < 20 {
		t.Fatalf("expected >= 20 catalog tools, got %d", len(tools))
	}
	if _, err := tr.StartJob("curl", "https://unauthorized.example.com", []string{"-I", "https://unauthorized.example.com"}, defaultScopePolicy()); err == nil {
		t.Fatal("expected out-of-scope job to be blocked")
	}
}
