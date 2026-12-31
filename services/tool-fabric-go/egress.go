package main

import (
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/netip"
	"os"
	"slices"
	"strings"
	"sync"
	"time"
)

const (
	EgressPolicyScopeOnly = "scope_only"
	EgressPolicyNone      = "none"
	egressBlockedHostCap  = 20
	egressDialTimeout     = 10 * time.Second
	egressReqTimeout      = 30 * time.Second
)

// ResolveFunc resolves a hostname to IP addresses. Injectable for DNS-rebinding tests.
type ResolveFunc func(ctx context.Context, host string) ([]netip.Addr, error)

func defaultResolver(ctx context.Context, host string) ([]netip.Addr, error) {
	ips, err := net.DefaultResolver.LookupIPAddr(ctx, host)
	if err != nil {
		return nil, err
	}
	out := make([]netip.Addr, 0, len(ips))
	for _, ip := range ips {
		if addr, ok := netip.AddrFromSlice(ip.IP); ok {
			out = append(out, addr.Unmap())
		}
	}
	return out, nil
}

// loadScopePolicyFromFile loads a ScopePolicy JSON file if it exists.
func loadScopePolicyFromFile(path string) (ScopePolicy, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return ScopePolicy{}, err
	}
	var sp ScopePolicy
	if err := json.Unmarshal(data, &sp); err != nil {
		return ScopePolicy{}, err
	}
	return sp, nil
}

func normalizeEgressPolicy(policy string) (string, error) {
	switch strings.ToLower(strings.TrimSpace(policy)) {
	case "", EgressPolicyScopeOnly:
		return EgressPolicyScopeOnly, nil
	case EgressPolicyNone:
		return EgressPolicyNone, nil
	default:
		return "", fmt.Errorf("unsupported egress_policy '%s' (expected scope_only or none)", policy)
	}
}

var (
	// Unconditionally blocked metadata & link-local ranges (never permitted even if wildcarded).
	alwaysBlockedPrefixes = []netip.Prefix{
		netip.MustParsePrefix("169.254.0.0/16"),   // IPv4 link-local & AWS/GCP/Azure metadata
		netip.MustParsePrefix("fe80::/10"),        // IPv6 link-local
		netip.MustParsePrefix("fd00:ec2::254/128"), // AWS IMDSv2 IPv6
		netip.MustParsePrefix("0.0.0.0/8"),        // Unspecified / "this network"
		netip.MustParsePrefix("::/128"),           // IPv6 unspecified
		netip.MustParsePrefix("224.0.0.0/4"),      // IPv4 multicast
		netip.MustParsePrefix("ff00::/8"),         // IPv6 multicast
	}

	// Private/RFC1918/CGNAT/loopback ranges blocked unless explicitly covered by AllowedCIDRs.
	restrictedPrivatePrefixes = []netip.Prefix{
		netip.MustParsePrefix("10.0.0.0/8"),
		netip.MustParsePrefix("172.16.0.0/12"),
		netip.MustParsePrefix("192.168.0.0/16"),
		netip.MustParsePrefix("100.64.0.0/10"),
		netip.MustParsePrefix("127.0.0.0/8"),
		netip.MustParsePrefix("::1/128"),
		netip.MustParsePrefix("fc00::/7"),
	}

	alwaysBlockedHosts = []string{
		"169.254.169.254",
		"metadata.google.internal",
		"metadata.goog",
		"metadata.azure.com",
		"metadata.internal",
	}
)

func normalizeHost(raw string) string {
	h := strings.TrimSpace(strings.ToLower(raw))
	h = strings.Trim(h, "[]")
	h = strings.TrimSuffix(h, ".")
	return h
}

func isAlwaysBlockedHost(host string) bool {
	h := normalizeHost(host)
	if slices.Contains(alwaysBlockedHosts, h) {
		return true
	}
	if addr, err := netip.ParseAddr(h); err == nil {
		return isAlwaysBlockedIP(addr)
	}
	return false
}

func isAlwaysBlockedIP(addr netip.Addr) bool {
	a := addr.Unmap()
	for _, p := range alwaysBlockedPrefixes {
		if p.Contains(a) {
			return true
		}
	}
	return false
}

func isRestrictedPrivateIP(addr netip.Addr) bool {
	a := addr.Unmap()
	for _, p := range restrictedPrivatePrefixes {
		if p.Contains(a) {
			return true
		}
	}
	return false
}

func cidrAllowsIP(cidrs []string, addr netip.Addr) bool {
	a := addr.Unmap()
	for _, raw := range cidrs {
		p, err := netip.ParsePrefix(strings.TrimSpace(raw))
		if err != nil {
			continue
		}
		if p.Contains(a) {
			return true
		}
	}
	return false
}

func domainAllowed(domains []string, host string) bool {
	h := normalizeHost(host)
	for _, pat := range domains {
		p := normalizeHost(pat)
		if domainMatches(p, h) {
			return true
		}
	}
	return false
}

func parseHostAndPort(raw, defaultPort string) (string, string, error) {
	s := strings.TrimSpace(raw)
	if s == "" {
		return "", "", fmt.Errorf("empty host")
	}
	if strings.HasPrefix(s, "[") && strings.HasSuffix(s, "]") {
		return normalizeHost(s), defaultPort, nil
	}
	if h, p, err := net.SplitHostPort(s); err == nil {
		if p == "" {
			p = defaultPort
		}
		return normalizeHost(h), p, nil
	}
	// Bare IPv6 address without brackets
	if addr, err := netip.ParseAddr(s); err == nil && addr.Is6() {
		return addr.Unmap().String(), defaultPort, nil
	}
	return normalizeHost(s), defaultPort, nil
}

// EgressProxy is a scope-enforcing forward HTTP/HTTPS CONNECT proxy bound to
// loopback or a container bridge interface. It validates both hostname and
// resolved IP addresses against scope.json, blocks metadata & unauthorized
// RFC1918 destinations, and pins the resolved IP at dial time to prevent DNS
// rebinding.
type EgressProxy struct {
	addr     string
	scope    ScopePolicy
	resolve  ResolveFunc
	server   *http.Server
	listener net.Listener

	mu           sync.Mutex
	blockedCount int
	blockedHosts []string
	blockedSeen  map[string]struct{}
}

func newEgressProxy(bindAddr string, scope ScopePolicy, resolver ResolveFunc) *EgressProxy {
	if bindAddr == "" {
		bindAddr = "127.0.0.1:0"
	}
	if resolver == nil {
		resolver = defaultResolver
	}
	return &EgressProxy{
		addr:         bindAddr,
		scope:        scope,
		resolve:      resolver,
		blockedHosts: make([]string, 0, egressBlockedHostCap),
		blockedSeen:  make(map[string]struct{}),
	}
}

func (e *EgressProxy) Start() error {
	ln, err := net.Listen("tcp", e.addr)
	if err != nil {
		return err
	}
	srv := &http.Server{
		Handler:           http.HandlerFunc(e.handleRequest),
		ReadHeaderTimeout: 15 * time.Second,
	}
	e.mu.Lock()
	e.listener = ln
	e.server = srv
	e.addr = ln.Addr().String()
	e.mu.Unlock()

	go func() {
		_ = srv.Serve(ln)
	}()
	return nil
}

func (e *EgressProxy) Close() {
	e.mu.Lock()
	srv := e.server
	e.server = nil
	e.mu.Unlock()
	if srv != nil {
		_ = srv.Close()
	}
}

func (e *EgressProxy) Addr() string {
	e.mu.Lock()
	defer e.mu.Unlock()
	return e.addr
}

func (e *EgressProxy) URL() string {
	return "http://" + e.Addr()
}

func (e *EgressProxy) Stats() (int, []string) {
	e.mu.Lock()
	defer e.mu.Unlock()
	out := make([]string, len(e.blockedHosts))
	copy(out, e.blockedHosts)
	return e.blockedCount, out
}

func (e *EgressProxy) recordBlocked(host string) {
	h := normalizeHost(host)
	if h == "" {
		h = "<empty>"
	}
	e.mu.Lock()
	defer e.mu.Unlock()
	e.blockedCount++
	if _, exists := e.blockedSeen[h]; exists {
		return
	}
	if len(e.blockedHosts) >= egressBlockedHostCap {
		return
	}
	e.blockedSeen[h] = struct{}{}
	e.blockedHosts = append(e.blockedHosts, h)
}

// AuthorizeAndResolve validates host against scope rules and resolves it once,
// returning a pinned IP address to dial. Any DNS rebinding to metadata or
// disallowed private/out-of-scope IPs is rejected before dialing.
func (e *EgressProxy) AuthorizeAndResolve(ctx context.Context, host string) (netip.Addr, error) {
	h := normalizeHost(host)
	if h == "" {
		return netip.Addr{}, fmt.Errorf("empty destination host")
	}
	if isAlwaysBlockedHost(h) {
		return netip.Addr{}, fmt.Errorf("metadata/link-local destination '%s' is unconditionally blocked", h)
	}

	// Literal IP path.
	if addr, err := netip.ParseAddr(h); err == nil {
		a := addr.Unmap()
		if isAlwaysBlockedIP(a) {
			return netip.Addr{}, fmt.Errorf("metadata/link-local IP '%s' is unconditionally blocked", a)
		}
		if isRestrictedPrivateIP(a) && !cidrAllowsIP(e.scope.AllowedCIDRs, a) {
			return netip.Addr{}, fmt.Errorf("private/RFC1918 IP '%s' is not allowed by scope CIDRs", a)
		}
		if !cidrAllowsIP(e.scope.AllowedCIDRs, a) && !domainAllowed(e.scope.AllowedDomains, a.String()) {
			return netip.Addr{}, fmt.Errorf("IP '%s' is outside active scope policy", a)
		}
		return a, nil
	}

	// Domain hostname path: enforce AllowedDomains BEFORE issuing any DNS query
	// so out-of-scope names cannot exfiltrate data via DNS lookups.
	if !domainAllowed(e.scope.AllowedDomains, h) {
		return netip.Addr{}, fmt.Errorf("host '%s' is outside allowed domains", h)
	}

	addrs, err := e.resolve(ctx, h)
	if err != nil {
		return netip.Addr{}, fmt.Errorf("dns lookup failed for '%s': %w", h, err)
	}
	if len(addrs) == 0 {
		return netip.Addr{}, fmt.Errorf("dns lookup returned no addresses for '%s'", h)
	}

	// Validate every resolved address to block DNS rebinding / dual-record bypasses.
	var pinned netip.Addr
	for _, raw := range addrs {
		a := raw.Unmap()
		if isAlwaysBlockedIP(a) {
			return netip.Addr{}, fmt.Errorf("host '%s' resolved to blocked metadata/link-local IP '%s'", h, a)
		}
		if isRestrictedPrivateIP(a) && !cidrAllowsIP(e.scope.AllowedCIDRs, a) {
			return netip.Addr{}, fmt.Errorf("host '%s' resolved to disallowed private/RFC1918 IP '%s'", h, a)
		}
		if !pinned.IsValid() {
			pinned = a
		}
	}
	return pinned, nil
}

func (e *EgressProxy) handleRequest(w http.ResponseWriter, r *http.Request) {
	if r.Method == http.MethodConnect {
		e.handleConnect(w, r)
		return
	}
	e.handleHTTP(w, r)
}

func (e *EgressProxy) handleConnect(w http.ResponseWriter, r *http.Request) {
	host, port, err := parseHostAndPort(r.Host, "443")
	if err != nil {
		e.recordBlocked(r.Host)
		w.Header().Set("X-Crenel-Egress", "blocked")
		http.Error(w, "egress blocked: "+err.Error(), http.StatusForbidden)
		return
	}

	ctx, cancel := context.WithTimeout(r.Context(), egressDialTimeout)
	defer cancel()

	pinnedIP, err := e.AuthorizeAndResolve(ctx, host)
	if err != nil {
		e.recordBlocked(host)
		w.Header().Set("X-Crenel-Egress", "blocked")
		http.Error(w, "egress blocked: "+err.Error(), http.StatusForbidden)
		return
	}

	hj, ok := w.(http.Hijacker)
	if !ok {
		http.Error(w, "hijacking unsupported", http.StatusInternalServerError)
		return
	}

	dialAddr := net.JoinHostPort(pinnedIP.String(), port)
	dialer := &net.Dialer{Timeout: egressDialTimeout}
	targetConn, err := dialer.DialContext(ctx, "tcp", dialAddr)
	if err != nil {
		http.Error(w, "egress dial failed: "+err.Error(), http.StatusBadGateway)
		return
	}

	clientConn, _, err := hj.Hijack()
	if err != nil {
		_ = targetConn.Close()
		return
	}

	_, _ = clientConn.Write([]byte("HTTP/1.1 200 Connection Established\r\n\r\n"))

	var wg sync.WaitGroup
	wg.Add(2)
	go func() {
		defer wg.Done()
		_, _ = io.Copy(targetConn, clientConn)
		if tc, ok := targetConn.(*net.TCPConn); ok {
			_ = tc.CloseWrite()
		}
	}()
	go func() {
		defer wg.Done()
		_, _ = io.Copy(clientConn, targetConn)
		if cc, ok := clientConn.(*net.TCPConn); ok {
			_ = cc.CloseWrite()
		}
	}()
	wg.Wait()
	_ = targetConn.Close()
	_ = clientConn.Close()
}

func (e *EgressProxy) handleHTTP(w http.ResponseWriter, r *http.Request) {
	rawHost := r.URL.Host
	if rawHost == "" {
		rawHost = r.Host
	}
	host, port, err := parseHostAndPort(rawHost, "80")
	if err != nil {
		e.recordBlocked(rawHost)
		w.Header().Set("X-Crenel-Egress", "blocked")
		http.Error(w, "egress blocked: "+err.Error(), http.StatusForbidden)
		return
	}

	ctx, cancel := context.WithTimeout(r.Context(), egressReqTimeout)
	defer cancel()

	pinnedIP, err := e.AuthorizeAndResolve(ctx, host)
	if err != nil {
		e.recordBlocked(host)
		w.Header().Set("X-Crenel-Egress", "blocked")
		http.Error(w, "egress blocked: "+err.Error(), http.StatusForbidden)
		return
	}

	scheme := strings.ToLower(r.URL.Scheme)
	if scheme != "http" && scheme != "https" {
		scheme = "http"
	}
	targetURL := r.URL.String()
	if !strings.HasPrefix(targetURL, "http://") && !strings.HasPrefix(targetURL, "https://") {
		targetURL = fmt.Sprintf("%s://%s%s", scheme, rawHost, r.URL.RequestURI())
	}

	outReq, err := http.NewRequestWithContext(ctx, r.Method, targetURL, r.Body)
	if err != nil {
		http.Error(w, "bad proxy request: "+err.Error(), http.StatusBadRequest)
		return
	}
	copyHeaders(outReq.Header, r.Header)
	outReq.Header.Del("Proxy-Connection")
	outReq.Header.Del("Proxy-Authorization")
	outReq.Host = rawHost

	dialAddr := net.JoinHostPort(pinnedIP.String(), port)
	dialer := &net.Dialer{Timeout: egressDialTimeout}
	tr := &http.Transport{
		DisableKeepAlives: true,
		DialContext: func(dctx context.Context, network, _ string) (net.Conn, error) {
			// Always dial the pinned IP validated above (prevents DNS rebinding).
			return dialer.DialContext(dctx, network, dialAddr)
		},
	}
	defer tr.CloseIdleConnections()

	client := &http.Client{
		Transport: tr,
		Timeout:   egressReqTimeout,
		CheckRedirect: func(req *http.Request, via []*http.Request) error {
			// Never follow redirects server-side; force the client to re-request
			// through the proxy so redirect targets undergo scope enforcement.
			return http.ErrUseLastResponse
		},
	}

	resp, err := client.Do(outReq)
	if err != nil {
		http.Error(w, "upstream error: "+err.Error(), http.StatusBadGateway)
		return
	}
	defer resp.Body.Close()

	copyHeaders(w.Header(), resp.Header)
	w.WriteHeader(resp.StatusCode)
	_, _ = io.Copy(w, resp.Body)
}
