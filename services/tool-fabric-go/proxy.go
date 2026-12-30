package main

import (
	"bufio"
	"bytes"
	"crypto/tls"
	"fmt"
	"io"
	"log"
	"net"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

const (
	maxBodyCapture  = 256 * 1024
	maxHistoryItems = 500
	interceptWait   = 120 * time.Second
)

type ProxyMessage struct {
	ID         int64  `json:"id"`
	Timestamp  string `json:"timestamp"`
	Source     string `json:"source"` // proxy | repeater
	Method     string `json:"method"`
	Scheme     string `json:"scheme"`
	Host       string `json:"host"`
	Path       string `json:"path"`
	Status     int    `json:"status"`
	MimeType   string `json:"mime_type"`
	Length     int    `json:"length"`
	DurationMs int64  `json:"duration_ms"`
	InScope    bool   `json:"in_scope"`
	RawRequest string `json:"raw_request"`
	RawResp    string `json:"raw_response"`
	Note       string `json:"note,omitempty"`
}

type InterceptItem struct {
	ID         string `json:"id"`
	Timestamp  string `json:"timestamp"`
	Method     string `json:"method"`
	Scheme     string `json:"scheme"`
	Host       string `json:"host"`
	Path       string `json:"path"`
	RawRequest string `json:"raw_request"`
	Reason     string `json:"reason"`
	decisionCh chan InterceptDecision
}

type InterceptDecision struct {
	Action     string `json:"action"` // forward | drop
	RawRequest string `json:"raw_request"`
}

type ProxyEngine struct {
	ca            *LocalCA
	addr          string
	mu            sync.RWMutex
	scope         ScopePolicy
	interceptOn   bool
	upstreamProxy string
	history       []ProxyMessage
	nextID        atomic.Int64
	interceptSeq  atomic.Int64
	intercepts    map[string]*InterceptItem
	server        *http.Server
	running       atomic.Bool
}

func newProxyEngine(addr string, ca *LocalCA, scope ScopePolicy) *ProxyEngine {
	return &ProxyEngine{
		ca:         ca,
		addr:       addr,
		scope:      scope,
		history:    make([]ProxyMessage, 0, 128),
		intercepts: make(map[string]*InterceptItem),
	}
}

func (p *ProxyEngine) Start() error {
	ln, err := net.Listen("tcp", p.addr)
	if err != nil {
		return err
	}
	srv := &http.Server{
		Handler:           http.HandlerFunc(p.handleProxyRequest),
		ReadHeaderTimeout: 30 * time.Second,
	}
	p.mu.Lock()
	p.server = srv
	p.addr = ln.Addr().String()
	p.mu.Unlock()
	p.running.Store(true)

	go func() {
		if err := srv.Serve(ln); err != nil && err != http.ErrServerClosed {
			log.Printf("proxy serve error: %v", err)
		}
		p.running.Store(false)
	}()
	return nil
}

func (p *ProxyEngine) Close() {
	p.mu.RLock()
	srv := p.server
	p.mu.RUnlock()
	if srv != nil {
		_ = srv.Close()
	}
	p.ForwardAll()
}

func (p *ProxyEngine) Addr() string {
	p.mu.RLock()
	defer p.mu.RUnlock()
	return p.addr
}

func (p *ProxyEngine) SetScope(s ScopePolicy) {
	p.mu.Lock()
	p.scope = s
	p.mu.Unlock()
}

func (p *ProxyEngine) Scope() ScopePolicy {
	p.mu.RLock()
	defer p.mu.RUnlock()
	return p.scope
}

func (p *ProxyEngine) SetIntercept(on bool) {
	p.mu.Lock()
	p.interceptOn = on
	p.mu.Unlock()
	if !on {
		p.ForwardAll()
	}
}

func (p *ProxyEngine) InterceptEnabled() bool {
	p.mu.RLock()
	defer p.mu.RUnlock()
	return p.interceptOn
}

func (p *ProxyEngine) SetUpstream(raw string) {
	p.mu.Lock()
	p.upstreamProxy = strings.TrimSpace(raw)
	p.mu.Unlock()
}

func (p *ProxyEngine) Upstream() string {
	p.mu.RLock()
	defer p.mu.RUnlock()
	return p.upstreamProxy
}

func (p *ProxyEngine) ListHistory(q, method string, status int, inScopeOnly bool) []ProxyMessage {
	ql := strings.ToLower(strings.TrimSpace(q))
	ml := strings.ToUpper(strings.TrimSpace(method))
	p.mu.RLock()
	defer p.mu.RUnlock()
	out := make([]ProxyMessage, 0, len(p.history))
	for i := len(p.history) - 1; i >= 0; i-- {
		m := p.history[i]
		if inScopeOnly && !m.InScope {
			continue
		}
		if ml != "" && m.Method != ml {
			continue
		}
		if status > 0 && m.Status != status {
			continue
		}
		if ql != "" {
			hay := strings.ToLower(m.Host + " " + m.Path + " " + m.RawRequest + " " + m.RawResp)
			if !strings.Contains(hay, ql) {
				continue
			}
		}
		out = append(out, m)
	}
	return out
}

func (p *ProxyEngine) HistoryCount() int {
	p.mu.RLock()
	defer p.mu.RUnlock()
	return len(p.history)
}

func (p *ProxyEngine) ClearHistory() {
	p.mu.Lock()
	p.history = p.history[:0]
	p.mu.Unlock()
}

func (p *ProxyEngine) ListIntercepts() []InterceptItem {
	p.mu.RLock()
	defer p.mu.RUnlock()
	out := make([]InterceptItem, 0, len(p.intercepts))
	for _, it := range p.intercepts {
		out = append(out, InterceptItem{
			ID:         it.ID,
			Timestamp:  it.Timestamp,
			Method:     it.Method,
			Scheme:     it.Scheme,
			Host:       it.Host,
			Path:       it.Path,
			RawRequest: it.RawRequest,
			Reason:     it.Reason,
		})
	}
	return out
}

func (p *ProxyEngine) DecideIntercept(id string, dec InterceptDecision) bool {
	p.mu.Lock()
	it, ok := p.intercepts[id]
	if ok {
		delete(p.intercepts, id)
	}
	p.mu.Unlock()
	if !ok {
		return false
	}
	select {
	case it.decisionCh <- dec:
	default:
	}
	return true
}

func (p *ProxyEngine) ForwardAll() int {
	p.mu.Lock()
	items := make([]*InterceptItem, 0, len(p.intercepts))
	for k, it := range p.intercepts {
		items = append(items, it)
		delete(p.intercepts, k)
	}
	p.mu.Unlock()
	for _, it := range items {
		select {
		case it.decisionCh <- InterceptDecision{Action: "forward", RawRequest: it.RawRequest}:
		default:
		}
	}
	return len(items)
}

func (p *ProxyEngine) record(m ProxyMessage) ProxyMessage {
	m.ID = p.nextID.Add(1)
	if m.Timestamp == "" {
		m.Timestamp = time.Now().UTC().Format(time.RFC3339)
	}
	p.mu.Lock()
	p.history = append(p.history, m)
	if len(p.history) > maxHistoryItems {
		copy(p.history, p.history[len(p.history)-maxHistoryItems:])
		p.history = p.history[:maxHistoryItems]
	}
	p.mu.Unlock()
	return m
}

func (p *ProxyEngine) transport(tlsSkipVerify bool) *http.Transport {
	tr := &http.Transport{
		TLSClientConfig: &tls.Config{InsecureSkipVerify: tlsSkipVerify}, // lab targets may use self-signed certs
	}
	up := p.Upstream()
	if up != "" {
		if u, err := url.Parse(up); err == nil {
			tr.Proxy = http.ProxyURL(u)
		}
	}
	return tr
}

func (p *ProxyEngine) handleProxyRequest(w http.ResponseWriter, r *http.Request) {
	if r.Method == http.MethodConnect {
		p.handleConnect(w, r)
		return
	}
	p.forwardHTTP(w, r, "http")
}

func (p *ProxyEngine) handleConnect(w http.ResponseWriter, r *http.Request) {
	hostPort := r.Host
	if !strings.Contains(hostPort, ":") {
		hostPort += ":443"
	}
	scope := p.Scope()
	dec := scope.CheckTarget("https://"+hostPort+"/", "")
	if !dec.Allowed && scope.BlockOutOfScope {
		http.Error(w, "blocked by crenel scope: "+dec.Reason, http.StatusForbidden)
		return
	}

	hj, ok := w.(http.Hijacker)
	if !ok {
		http.Error(w, "hijacking unsupported", http.StatusInternalServerError)
		return
	}
	clientConn, _, err := hj.Hijack()
	if err != nil {
		return
	}
	_, _ = clientConn.Write([]byte("HTTP/1.1 200 Connection Established\r\n\r\n"))

	// Pass out-of-scope TLS through uninspected when block_out_of_scope is false.
	if !dec.Allowed {
		targetConn, err := net.DialTimeout("tcp", hostPort, 10*time.Second)
		if err != nil {
			_ = clientConn.Close()
			return
		}
		go func() {
			defer targetConn.Close()
			defer clientConn.Close()
			_, _ = io.Copy(targetConn, clientConn)
		}()
		go func() {
			defer targetConn.Close()
			defer clientConn.Close()
			_, _ = io.Copy(clientConn, targetConn)
		}()
		return
	}

	cert, err := p.ca.CertForHost(hostPort)
	if err != nil {
		_ = clientConn.Close()
		return
	}
	tlsConn := tls.Server(clientConn, &tls.Config{
		Certificates: []tls.Certificate{*cert},
	})
	if err := tlsConn.Handshake(); err != nil {
		_ = tlsConn.Close()
		return
	}
	defer tlsConn.Close()

	br := bufio.NewReader(tlsConn)
	for {
		req, err := http.ReadRequest(br)
		if err != nil {
			return
		}
		req.URL.Scheme = "https"
		req.URL.Host = hostPort
		if req.Host == "" {
			req.Host = hostPort
		}
		rw := &rawConnResponseWriter{conn: tlsConn, header: make(http.Header)}
		p.forwardHTTP(rw, req, "https")
		rw.finish()
		if req.Close {
			return
		}
	}
}

func (p *ProxyEngine) forwardHTTP(w http.ResponseWriter, r *http.Request, defaultScheme string) {
	start := time.Now()
	scheme := r.URL.Scheme
	if scheme == "" {
		scheme = defaultScheme
	}
	host := r.URL.Host
	if host == "" {
		host = r.Host
	}
	path := r.URL.RequestURI()
	if path == "" {
		path = "/"
	}
	fullURL := fmt.Sprintf("%s://%s%s", scheme, host, path)

	scope := p.Scope()
	dec := scope.CheckTarget(fullURL, "")
	if !dec.Allowed && scope.BlockOutOfScope {
		http.Error(w, "blocked by crenel scope: "+dec.Reason, http.StatusForbidden)
		return
	}

	bodyBytes, _ := io.ReadAll(io.LimitReader(r.Body, maxBodyCapture))
	_ = r.Body.Close()

	rawReq := formatRawRequest(r, bodyBytes)
	method := r.Method

	if dec.Allowed && p.InterceptEnabled() {
		id := fmt.Sprintf("int-%d", p.interceptSeq.Add(1))
		item := &InterceptItem{
			ID:         id,
			Timestamp:  time.Now().UTC().Format(time.RFC3339),
			Method:     method,
			Scheme:     scheme,
			Host:       host,
			Path:       path,
			RawRequest: rawReq,
			Reason:     "Intercept is ON for in-scope traffic",
			decisionCh: make(chan InterceptDecision, 1),
		}
		p.mu.Lock()
		p.intercepts[id] = item
		p.mu.Unlock()

		var choice InterceptDecision
		select {
		case choice = <-item.decisionCh:
		case <-time.After(interceptWait):
			p.mu.Lock()
			delete(p.intercepts, id)
			p.mu.Unlock()
			choice = InterceptDecision{Action: "forward", RawRequest: rawReq}
		}

		if choice.Action == "drop" {
			http.Error(w, "dropped by crenel intercept", http.StatusBadGateway)
			p.record(ProxyMessage{
				Source:     "proxy",
				Method:     method,
				Scheme:     scheme,
				Host:       host,
				Path:       path,
				Status:     http.StatusBadGateway,
				DurationMs: time.Since(start).Milliseconds(),
				InScope:    true,
				RawRequest: rawReq,
				RawResp:    "HTTP/1.1 502 Bad Gateway\r\n\r\n[DROPPED BY INTERCEPT]",
				Note:       "dropped",
			})
			return
		}
		if strings.TrimSpace(choice.RawRequest) != "" && choice.RawRequest != rawReq {
			rawReq = choice.RawRequest
			if parsed, err := parseRawHTTPRequest(rawReq, scheme, host); err == nil {
				r = parsed
				method = r.Method
				bodyBytes, _ = io.ReadAll(io.LimitReader(r.Body, maxBodyCapture))
				_ = r.Body.Close()
			}
		}
	}

	outReq, err := http.NewRequestWithContext(r.Context(), method, fullURL, bytes.NewReader(bodyBytes))
	if err != nil {
		http.Error(w, err.Error(), http.StatusBadGateway)
		return
	}
	copyHeaders(outReq.Header, r.Header)
	outReq.Header.Del("Proxy-Connection")
	outReq.Header.Del("Proxy-Authorization")
	outReq.Host = host

	client := &http.Client{
		Transport: p.transport(true),
		Timeout:   30 * time.Second,
		CheckRedirect: func(req *http.Request, via []*http.Request) error {
			return http.ErrUseLastResponse
		},
	}
	resp, err := client.Do(outReq)
	if err != nil {
		http.Error(w, "upstream error: "+err.Error(), http.StatusBadGateway)
		return
	}
	defer resp.Body.Close()

	respBody, _ := io.ReadAll(io.LimitReader(resp.Body, maxBodyCapture))
	copyHeaders(w.Header(), resp.Header)
	w.Header().Set("Content-Length", strconv.Itoa(len(respBody)))
	w.WriteHeader(resp.StatusCode)
	_, _ = w.Write(respBody)

	if dec.Allowed {
		rawResp := formatRawResponse(resp, respBody)
		p.record(ProxyMessage{
			Source:     "proxy",
			Method:     method,
			Scheme:     scheme,
			Host:       host,
			Path:       path,
			Status:     resp.StatusCode,
			MimeType:   shortMime(resp.Header.Get("Content-Type")),
			Length:     len(respBody),
			DurationMs: time.Since(start).Milliseconds(),
			InScope:    true,
			RawRequest: rawReq,
			RawResp:    rawResp,
		})
	}
}

func (p *ProxyEngine) SendRepeater(targetScheme, targetHost, rawRequest string) (ProxyMessage, error) {
	start := time.Now()
	scheme := strings.ToLower(strings.TrimSpace(targetScheme))
	if scheme != "https" {
		scheme = "http"
	}
	host := strings.TrimSpace(targetHost)
	parsed, err := parseRawHTTPRequest(rawRequest, scheme, host)
	if err != nil {
		return ProxyMessage{}, err
	}
	if host == "" {
		host = parsed.Host
	}
	if host == "" {
		return ProxyMessage{}, fmt.Errorf("missing target Host header")
	}
	fullURL := fmt.Sprintf("%s://%s%s", scheme, host, parsed.URL.RequestURI())
	scope := p.Scope()
	dec := scope.CheckTarget(fullURL, "active_safe")
	if !dec.Allowed {
		return ProxyMessage{}, fmt.Errorf("scope blocked: %s", dec.Reason)
	}

	parsed.URL, err = url.Parse(fullURL)
	if err != nil {
		return ProxyMessage{}, err
	}
	parsed.RequestURI = ""
	parsed.Host = host

	client := &http.Client{
		Transport: p.transport(true),
		Timeout:   20 * time.Second,
		CheckRedirect: func(req *http.Request, via []*http.Request) error {
			return http.ErrUseLastResponse
		},
	}
	resp, err := client.Do(parsed)
	if err != nil {
		return ProxyMessage{}, err
	}
	defer resp.Body.Close()

	respBody, _ := io.ReadAll(io.LimitReader(resp.Body, maxBodyCapture))
	rawResp := formatRawResponse(resp, respBody)
	msg := p.record(ProxyMessage{
		Source:     "repeater",
		Method:     parsed.Method,
		Scheme:     scheme,
		Host:       host,
		Path:       parsed.URL.RequestURI(),
		Status:     resp.StatusCode,
		MimeType:   shortMime(resp.Header.Get("Content-Type")),
		Length:     len(respBody),
		DurationMs: time.Since(start).Milliseconds(),
		InScope:    true,
		RawRequest: rawRequest,
		RawResp:    rawResp,
	})
	return msg, nil
}

func formatRawRequest(r *http.Request, body []byte) string {
	var b strings.Builder
	reqURI := r.URL.RequestURI()
	if reqURI == "" {
		reqURI = "/"
	}
	fmt.Fprintf(&b, "%s %s %s\r\n", r.Method, reqURI, r.Proto)
	host := r.Host
	if host == "" {
		host = r.URL.Host
	}
	if host != "" {
		fmt.Fprintf(&b, "Host: %s\r\n", host)
	}
	for k, vals := range r.Header {
		if strings.EqualFold(k, "Host") {
			continue
		}
		for _, v := range vals {
			fmt.Fprintf(&b, "%s: %s\r\n", k, v)
		}
	}
	b.WriteString("\r\n")
	if len(body) > 0 {
		b.Write(body)
	}
	return b.String()
}

func formatRawResponse(r *http.Response, body []byte) string {
	var b strings.Builder
	fmt.Fprintf(&b, "%s %s\r\n", r.Proto, r.Status)
	for k, vals := range r.Header {
		for _, v := range vals {
			fmt.Fprintf(&b, "%s: %s\r\n", k, v)
		}
	}
	b.WriteString("\r\n")
	if len(body) > 0 {
		b.Write(body)
	}
	return b.String()
}

func parseRawHTTPRequest(raw, defaultScheme, defaultHost string) (*http.Request, error) {
	normalized := strings.ReplaceAll(raw, "\r\n", "\n")
	parts := strings.SplitN(normalized, "\n\n", 2)
	head := strings.Split(parts[0], "\n")
	if len(head) == 0 || strings.TrimSpace(head[0]) == "" {
		return nil, fmt.Errorf("empty request line")
	}
	reqLine := strings.Fields(strings.TrimSpace(head[0]))
	if len(reqLine) < 2 {
		return nil, fmt.Errorf("invalid request line: %s", head[0])
	}
	method := strings.ToUpper(reqLine[0])
	target := reqLine[1]
	if !strings.HasPrefix(target, "/") && !strings.HasPrefix(target, "http") {
		target = "/" + target
	}
	body := ""
	if len(parts) == 2 {
		body = parts[1]
	}

	headers := make(http.Header)
	host := defaultHost
	for _, line := range head[1:] {
		if line == "" {
			continue
		}
		k, v, ok := strings.Cut(line, ":")
		if !ok {
			continue
		}
		k = strings.TrimSpace(k)
		v = strings.TrimSpace(v)
		if strings.EqualFold(k, "Host") {
			host = v
			continue
		}
		if strings.EqualFold(k, "Content-Length") {
			continue
		}
		headers.Add(k, v)
	}

	fullURL := target
	if !strings.HasPrefix(target, "http://") && !strings.HasPrefix(target, "https://") {
		fullURL = fmt.Sprintf("%s://%s%s", defaultScheme, host, target)
	}
	req, err := http.NewRequest(method, fullURL, strings.NewReader(body))
	if err != nil {
		return nil, err
	}
	req.Header = headers
	req.Host = host
	if len(body) > 0 {
		req.ContentLength = int64(len(body))
	}
	return req, nil
}

func copyHeaders(dst, src http.Header) {
	for k, vals := range src {
		for _, v := range vals {
			dst.Add(k, v)
		}
	}
}

func shortMime(ct string) string {
	ct = strings.TrimSpace(strings.Split(ct, ";")[0])
	if ct == "" {
		return "-"
	}
	return ct
}

type rawConnResponseWriter struct {
	conn        net.Conn
	header      http.Header
	wroteHeader bool
	buf         bytes.Buffer
}

func (rw *rawConnResponseWriter) Header() http.Header { return rw.header }

func (rw *rawConnResponseWriter) WriteHeader(code int) {
	if rw.wroteHeader {
		return
	}
	rw.wroteHeader = true
	statusText := http.StatusText(code)
	if statusText == "" {
		statusText = "OK"
	}
	fmt.Fprintf(&rw.buf, "HTTP/1.1 %d %s\r\n", code, statusText)
	if rw.header.Get("Connection") == "" {
		rw.header.Set("Connection", "close")
	}
	for k, vals := range rw.header {
		for _, v := range vals {
			fmt.Fprintf(&rw.buf, "%s: %s\r\n", k, v)
		}
	}
	rw.buf.WriteString("\r\n")
}

func (rw *rawConnResponseWriter) Write(p []byte) (int, error) {
	if !rw.wroteHeader {
		rw.WriteHeader(http.StatusOK)
	}
	return rw.buf.Write(p)
}

func (rw *rawConnResponseWriter) finish() {
	_, _ = rw.conn.Write(rw.buf.Bytes())
}
