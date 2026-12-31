package main

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"net/netip"
	"net/url"
	"os/exec"
	"slices"
	"strings"
	"sync/atomic"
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

func sendRawConnect(t *testing.T, proxyAddr, hostPort string) string {
	t.Helper()
	conn, err := net.DialTimeout("tcp", proxyAddr, 3*time.Second)
	if err != nil {
		t.Fatalf("dial proxy: %v", err)
	}
	defer conn.Close()
	_ = conn.SetDeadline(time.Now().Add(3 * time.Second))
	fmt.Fprintf(conn, "CONNECT %s HTTP/1.1\r\nHost: %s\r\n\r\n", hostPort, hostPort)
	line, err := bufio.NewReader(conn).ReadString('\n')
	if err != nil {
		t.Fatalf("read connect status: %v", err)
	}
	return strings.TrimSpace(line)
}

func TestEgressProxyBlocksOutOfScopeMetadataAndRFC1918(t *testing.T) {
	target := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		_, _ = w.Write([]byte("in-scope-ok"))
	}))
	defer target.Close()

	scope := defaultScopePolicy()
	// Even if a misconfigured scope lists metadata, egress proxy must still drop it.
	scope.AllowedDomains = append(scope.AllowedDomains, "169.254.169.254")
	scope.AllowedCIDRs = append(scope.AllowedCIDRs, "169.254.0.0/16")

	ep := newEgressProxy("127.0.0.1:0", scope, func(ctx context.Context, host string) ([]netip.Addr, error) {
		return nil, fmt.Errorf("unexpected DNS lookup for %s", host)
	})
	if err := ep.Start(); err != nil {
		t.Fatalf("egress start: %v", err)
	}
	defer ep.Close()

	proxyURL, _ := url.Parse(ep.URL())
	client := &http.Client{
		Transport: &http.Transport{Proxy: http.ProxyURL(proxyURL)},
		Timeout:   5 * time.Second,
	}

	// 1. In-scope loopback target succeeds.
	resp, err := client.Get(target.URL)
	if err != nil {
		t.Fatalf("in-scope GET failed: %v", err)
	}
	body, _ := io.ReadAll(resp.Body)
	resp.Body.Close()
	if resp.StatusCode != http.StatusOK || string(body) != "in-scope-ok" {
		t.Fatalf("unexpected in-scope response: %d %q", resp.StatusCode, string(body))
	}

	// 2. Out-of-scope HTTP, metadata, IPv4-mapped metadata, and RFC1918 are blocked.
	blockedURLs := []string{
		"http://evil.example.com/",
		"http://169.254.169.254/latest/meta-data/",
		"http://[::ffff:169.254.169.254]/latest/meta-data/",
		"http://metadata.google.internal/computeMetadata/v1/",
		"http://10.0.0.1/",
		"http://172.16.0.5/",
		"http://192.168.1.1/",
	}
	for _, u := range blockedURLs {
		r, err := client.Get(u)
		if err != nil {
			t.Fatalf("GET %s returned transport error instead of 403: %v", u, err)
		}
		r.Body.Close()
		if r.StatusCode != http.StatusForbidden {
			t.Fatalf("expected 403 for %s, got %d", u, r.StatusCode)
		}
		if r.Header.Get("X-Crenel-Egress") != "blocked" {
			t.Fatalf("expected X-Crenel-Egress: blocked for %s", u)
		}
	}

	// 3. HTTPS CONNECT to out-of-scope host and metadata endpoint is blocked.
	for _, hp := range []string{"evil.example.com:443", "169.254.169.254:443"} {
		status := sendRawConnect(t, ep.Addr(), hp)
		if !strings.Contains(status, "403") {
			t.Fatalf("expected CONNECT %s to return 403, got %q", hp, status)
		}
	}

	// 4. Blocked host list is capped at 20 unique hosts while count continues incrementing.
	for i := range 25 {
		u := fmt.Sprintf("http://blocked-%d.example.org/", i)
		r, err := client.Get(u)
		if err != nil {
			t.Fatalf("GET %s: %v", u, err)
		}
		r.Body.Close()
		if r.StatusCode != http.StatusForbidden {
			t.Fatalf("expected 403 for %s, got %d", u, r.StatusCode)
		}
	}
	count, hosts := ep.Stats()
	if count != len(blockedURLs)+2+25 {
		t.Fatalf("expected blocked count %d, got %d", len(blockedURLs)+2+25, count)
	}
	if len(hosts) != egressBlockedHostCap {
		t.Fatalf("expected blocked hosts capped at %d, got %d", egressBlockedHostCap, len(hosts))
	}
}

func TestEgressProxyBlocksDNSRebindingAndPinsIP(t *testing.T) {
	target := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		_, _ = w.Write([]byte("pinned-ok"))
	}))
	defer target.Close()
	tu, _ := url.Parse(target.URL)

	scope := defaultScopePolicy()
	scope.AllowedDomains = []string{"*.local"}

	var pinCalls atomic.Int32
	var exfilCalls atomic.Int32

	ep := newEgressProxy("127.0.0.1:0", scope, func(ctx context.Context, host string) ([]netip.Addr, error) {
		switch host {
		case "rebind-meta.local":
			return []netip.Addr{netip.MustParseAddr("169.254.169.254")}, nil
		case "rebind-rfc1918.local":
			return []netip.Addr{netip.MustParseAddr("10.0.0.99")}, nil
		case "pin.local":
			if pinCalls.Add(1) == 1 {
				return []netip.Addr{netip.MustParseAddr("127.0.0.1")}, nil
			}
			return []netip.Addr{netip.MustParseAddr("169.254.169.254")}, nil
		default:
			exfilCalls.Add(1)
			return []netip.Addr{netip.MustParseAddr("93.184.216.34")}, nil
		}
	})
	if err := ep.Start(); err != nil {
		t.Fatalf("egress start: %v", err)
	}
	defer ep.Close()

	proxyURL, _ := url.Parse(ep.URL())
	client := &http.Client{
		Transport: &http.Transport{Proxy: http.ProxyURL(proxyURL)},
		Timeout:   5 * time.Second,
	}

	// DNS rebinding to metadata or unauthorized RFC1918 is blocked.
	for _, host := range []string{"rebind-meta.local", "rebind-rfc1918.local"} {
		r, err := client.Get("http://" + host + "/")
		if err != nil {
			t.Fatalf("GET %s: %v", host, err)
		}
		r.Body.Close()
		if r.StatusCode != http.StatusForbidden {
			t.Fatalf("expected 403 for %s, got %d", host, r.StatusCode)
		}
	}

	// Out-of-scope domain must not even trigger a DNS lookup.
	r, err := client.Get("http://secret.attacker.example/")
	if err != nil {
		t.Fatalf("GET attacker: %v", err)
	}
	r.Body.Close()
	if r.StatusCode != http.StatusForbidden {
		t.Fatalf("expected 403 for attacker domain, got %d", r.StatusCode)
	}
	if exfilCalls.Load() != 0 {
		t.Fatalf("expected 0 DNS lookups for out-of-scope domain, got %d", exfilCalls.Load())
	}

	// Single lookup + pinned IP dial succeeds without re-resolving.
	r, err = client.Get("http://pin.local:" + tu.Port() + "/")
	if err != nil {
		t.Fatalf("GET pin.local: %v", err)
	}
	body, _ := io.ReadAll(r.Body)
	r.Body.Close()
	if r.StatusCode != http.StatusOK || string(body) != "pinned-ok" {
		t.Fatalf("unexpected pin.local response: %d %q", r.StatusCode, string(body))
	}
	if pinCalls.Load() != 1 {
		t.Fatalf("expected exactly 1 DNS lookup for pinned dial, got %d", pinCalls.Load())
	}
}

func TestEgressProxyDoesNotFollowRedirectToMetadata(t *testing.T) {
	target := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		http.Redirect(w, r, "http://169.254.169.254/latest/meta-data/", http.StatusFound)
	}))
	defer target.Close()

	ep := newEgressProxy("127.0.0.1:0", defaultScopePolicy(), nil)
	if err := ep.Start(); err != nil {
		t.Fatalf("egress start: %v", err)
	}
	defer ep.Close()

	proxyURL, _ := url.Parse(ep.URL())
	noFollow := &http.Client{
		Transport: &http.Transport{Proxy: http.ProxyURL(proxyURL)},
		Timeout:   5 * time.Second,
		CheckRedirect: func(req *http.Request, via []*http.Request) error {
			return http.ErrUseLastResponse
		},
	}
	resp, err := noFollow.Get(target.URL)
	if err != nil {
		t.Fatalf("GET redirect source: %v", err)
	}
	resp.Body.Close()
	if resp.StatusCode != http.StatusFound {
		t.Fatalf("expected proxy to return 302 untouched, got %d", resp.StatusCode)
	}

	// Following the redirect through the proxy must hit 403.
	follow := &http.Client{
		Transport: &http.Transport{Proxy: http.ProxyURL(proxyURL)},
		Timeout:   5 * time.Second,
	}
	resp2, err := follow.Get(target.URL)
	if err != nil {
		t.Fatalf("GET redirect follow: %v", err)
	}
	resp2.Body.Close()
	if resp2.StatusCode != http.StatusForbidden {
		t.Fatalf("expected redirected metadata request to be blocked with 403, got %d", resp2.StatusCode)
	}
}

func TestContainerArgsHardening(t *testing.T) {
	argsNone := buildContainerArgs(ContainerConfig{
		Runtime:       RuntimePodman,
		ContainerName: "crenel-job-1",
		Image:         "crenel/web-recon:v4.0",
		Binary:        "nmap",
		Args:          []string{"-sV", "127.0.0.1"},
		MemoryMB:      256,
		EgressPolicy:  EgressPolicyNone,
	})
	for _, flag := range []string{
		"--rm",
		"--read-only",
		"--cap-drop=ALL",
		"--security-opt=no-new-privileges",
		"--pids-limit",
		"--memory",
		"256m",
		"--cpus",
		"--tmpfs",
		"/tmp:rw,noexec,nosuid,size=64m",
		"--network=none",
		"--user",
		"65532:65532",
	} {
		if !slices.Contains(argsNone, flag) {
			t.Fatalf("missing required hardening flag %q in %v", flag, argsNone)
		}
	}
	for _, a := range argsNone {
		if strings.HasPrefix(a, "HTTP_PROXY=") {
			t.Fatalf("did not expect proxy env with egress_policy=none: %v", argsNone)
		}
		if a == "-v" {
			t.Fatalf("did not expect ambient host bind mount: %v", argsNone)
		}
	}

	argsScope := buildContainerArgs(ContainerConfig{
		Runtime:       RuntimeDocker,
		ContainerName: "crenel-job-2",
		Image:         "crenel/web-recon:v4.0",
		Binary:        "curl",
		Args:          []string{"http://127.0.0.1:8080"},
		MemoryMB:      512,
		EgressPolicy:  EgressPolicyScopeOnly,
		ProxyURL:      "http://host.docker.internal:55555",
	})
	if !slices.Contains(argsScope, "--add-host=host.docker.internal:host-gateway") {
		t.Fatalf("expected docker host-gateway flag: %v", argsScope)
	}
	if !slices.Contains(argsScope, "HTTP_PROXY=http://host.docker.internal:55555") {
		t.Fatalf("expected HTTP_PROXY env var: %v", argsScope)
	}

	bwrapNone := buildBubblewrapArgs("/usr/bin/curl", []string{"-I"}, EgressPolicyNone)
	if !slices.Contains(bwrapNone, "--unshare-net") {
		t.Fatalf("expected --unshare-net for bubblewrap with egress_policy=none: %v", bwrapNone)
	}
	bwrapScope := buildBubblewrapArgs("/usr/bin/curl", []string{"-I"}, EgressPolicyScopeOnly)
	if slices.Contains(bwrapScope, "--unshare-net") {
		t.Fatalf("did not expect --unshare-net when egress_policy=scope_only: %v", bwrapScope)
	}
}

func TestRuntimeResolutionFallbackOrder(t *testing.T) {
	rt, note := resolveRuntime(RuntimeAuto, RuntimeStatus{Podman: true, Docker: true, Bwrap: true})
	if rt != RuntimePodman || note != "" {
		t.Fatalf("expected podman without fallback note, got %q (%q)", rt, note)
	}
	rt, note = resolveRuntime(RuntimeAuto, RuntimeStatus{Docker: true, Bwrap: true})
	if rt != RuntimeDocker || note != "" {
		t.Fatalf("expected docker without fallback note, got %q (%q)", rt, note)
	}
	rt, note = resolveRuntime(RuntimePodman, RuntimeStatus{Bwrap: true})
	if rt != RuntimeBubblewrap || note == "" {
		t.Fatalf("expected fallback to bubblewrap with note, got %q (%q)", rt, note)
	}
	rt, note = resolveRuntime(RuntimeDocker, RuntimeStatus{})
	if rt != RuntimeDirect || note == "" {
		t.Fatalf("expected direct with warning note, got %q (%q)", rt, note)
	}
}

func TestSafeBuffer4MiBCapAndTruncation(t *testing.T) {
	var buf safeBuffer
	exact := bytes.Repeat([]byte("a"), maxJobOutputBytes)
	if _, err := buf.Write(exact); err != nil {
		t.Fatalf("write exact: %v", err)
	}
	if buf.Truncated() {
		t.Fatal("expected exact 4 MiB output NOT to be marked truncated")
	}
	if len(buf.String()) != maxJobOutputBytes {
		t.Fatalf("expected %d bytes, got %d", maxJobOutputBytes, len(buf.String()))
	}

	if _, err := buf.Write([]byte("extra-bytes")); err != nil {
		t.Fatalf("write overflow: %v", err)
	}
	if !buf.Truncated() {
		t.Fatal("expected overflow beyond 4 MiB to set truncated=true")
	}
	if len(buf.String()) != maxJobOutputBytes {
		t.Fatalf("expected buffer capped at %d bytes, got %d", maxJobOutputBytes, len(buf.String()))
	}
}

func waitForJobDone(t *testing.T, tr *ToolRunner, id string, wait time.Duration) *ToolJob {
	t.Helper()
	deadline := time.Now().Add(wait)
	for time.Now().Before(deadline) {
		j, ok := tr.GetJob(id)
		if ok && j.Status != "running" {
			return j
		}
		time.Sleep(50 * time.Millisecond)
	}
	t.Fatalf("job %s did not finish within %s", id, wait)
	return nil
}

func TestJobTimeoutKillsHungProcess(t *testing.T) {
	sleepPath, err := exec.LookPath("sleep")
	if err != nil {
		t.Skip("sleep binary not available")
	}
	tr := newToolRunner()
	spec := ToolSpec{
		ID:       "test-sleep",
		Name:     "sleep",
		Binary:   "sleep",
		Category: "recon",
		RiskTier: "passive",
		Path:     sleepPath,
	}
	start := time.Now()
	job, err := tr.launchJob(spec, "http://127.0.0.1", []string{"30"}, "", defaultScopePolicy(), RuntimeDirect, "", 1, 128, EgressPolicyNone)
	if err != nil {
		t.Fatalf("launchJob: %v", err)
	}
	done := waitForJobDone(t, tr, job.ID, 6*time.Second)
	if time.Since(start) > 6*time.Second {
		t.Fatalf("timeout took too long: %s", time.Since(start))
	}
	if !done.TimedOut || done.Status != "failed" || done.ExitCode != 124 {
		t.Fatalf("expected timed out failed job (124), got status=%s timed_out=%v exit_code=%d", done.Status, done.TimedOut, done.ExitCode)
	}
}

func TestJobCancelViaHTTPDeleteAndPost(t *testing.T) {
	sleepPath, err := exec.LookPath("sleep")
	if err != nil {
		t.Skip("sleep binary not available")
	}
	ca, err := loadOrCreateCA(t.TempDir())
	if err != nil {
		t.Fatalf("ca: %v", err)
	}
	proxy := newProxyEngine("127.0.0.1:0", ca, defaultScopePolicy())
	tr := newToolRunner()
	srv := &FabricServer{proxy: proxy, tools: tr, ca: ca}
	ts := httptest.NewServer(srv.routes())
	defer ts.Close()

	// Health endpoint reports Stage 4 capabilities.
	hResp, err := http.Get(ts.URL + "/health")
	if err != nil {
		t.Fatalf("GET /health: %v", err)
	}
	var hData map[string]any
	_ = json.NewDecoder(hResp.Body).Decode(&hData)
	hResp.Body.Close()
	if hData["egress_proxy_supported"] != true {
		t.Fatalf("expected egress_proxy_supported=true in /health, got %+v", hData)
	}

	spec := ToolSpec{ID: "test-sleep", Name: "sleep", Binary: "sleep", Category: "recon", RiskTier: "passive", Path: sleepPath}

	for _, method := range []string{http.MethodDelete, http.MethodPost} {
		job, err := tr.launchJob(spec, "http://127.0.0.1", []string{"30"}, "", defaultScopePolicy(), RuntimeDirect, "", 30, 128, EgressPolicyNone)
		if err != nil {
			t.Fatalf("launchJob (%s): %v", method, err)
		}
		req, _ := http.NewRequest(method, ts.URL+"/api/jobs/"+job.ID+"/cancel", nil)
		resp, err := http.DefaultClient.Do(req)
		if err != nil {
			t.Fatalf("%s cancel: %v", method, err)
		}
		resp.Body.Close()
		if resp.StatusCode != http.StatusOK {
			t.Fatalf("expected 200 on %s cancel, got %d", method, resp.StatusCode)
		}
		done := waitForJobDone(t, tr, job.ID, 5*time.Second)
		if done.Status != "cancelled" {
			t.Fatalf("expected cancelled after %s, got status=%s exit_code=%d", method, done.Status, done.ExitCode)
		}
	}

	// Reject invalid runtime/egress policy values cleanly.
	if _, err := tr.StartJobWithOptions(JobOptions{ToolID: "curl", Target: "http://127.0.0.1", Runtime: "invalid"}, defaultScopePolicy()); err == nil {
		t.Fatal("expected error for unsupported runtime")
	}
	if _, err := tr.StartJobWithOptions(JobOptions{ToolID: "curl", Target: "http://127.0.0.1", EgressPolicy: "allow_all"}, defaultScopePolicy()); err == nil {
		t.Fatal("expected error for unsupported egress_policy")
	}
}
