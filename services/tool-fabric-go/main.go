package main

import (
	"encoding/json"
	"log"
	"net/http"
	"os"
	"strconv"
	"strings"
	"time"
)

type FabricServer struct {
	proxy *ProxyEngine
	tools *ToolRunner
	ca    *LocalCA
}

func writeJSON(w http.ResponseWriter, code int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(code)
	_ = json.NewEncoder(w).Encode(v)
}

func (s *FabricServer) routes() http.Handler {
	mux := http.NewServeMux()

	mux.HandleFunc("GET /health", func(w http.ResponseWriter, r *http.Request) {
		tools := s.tools.ListTools()
		installed := 0
		for _, t := range tools {
			if t.Installed {
				installed++
			}
		}
		rt := detectRuntimes()
		writeJSON(w, http.StatusOK, map[string]any{
			"status":                 "ok",
			"service":                "crenel-fabric-go",
			"proxy_addr":             s.proxy.Addr(),
			"proxy_running":          s.proxy.running.Load(),
			"intercept_enabled":      s.proxy.InterceptEnabled(),
			"upstream_proxy":         s.proxy.Upstream(),
			"history_count":          s.proxy.HistoryCount(),
			"intercept_count":        len(s.proxy.ListIntercepts()),
			"tools_total":            len(tools),
			"tools_installed":        installed,
			"ca_cert_path":           s.ca.certPath,
			"engagement_name":        s.proxy.Scope().EngagementName,
			"block_out_of_scope":     s.proxy.Scope().BlockOutOfScope,
			"runtime_preferred":      rt.Preferred,
			"egress_proxy_supported": true,
		})
	})

	mux.HandleFunc("GET /api/scope", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, http.StatusOK, s.proxy.Scope())
	})

	mux.HandleFunc("PUT /api/scope", func(w http.ResponseWriter, r *http.Request) {
		var sp ScopePolicy
		if err := json.NewDecoder(r.Body).Decode(&sp); err != nil {
			writeJSON(w, http.StatusBadRequest, map[string]string{"error": err.Error()})
			return
		}
		s.proxy.SetScope(sp)
		writeJSON(w, http.StatusOK, sp)
	})

	mux.HandleFunc("POST /api/proxy/config", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			InterceptEnabled *bool   `json:"intercept_enabled"`
			UpstreamProxy    *string `json:"upstream_proxy"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			writeJSON(w, http.StatusBadRequest, map[string]string{"error": err.Error()})
			return
		}
		if req.InterceptEnabled != nil {
			s.proxy.SetIntercept(*req.InterceptEnabled)
		}
		if req.UpstreamProxy != nil {
			s.proxy.SetUpstream(*req.UpstreamProxy)
		}
		writeJSON(w, http.StatusOK, map[string]any{
			"intercept_enabled": s.proxy.InterceptEnabled(),
			"upstream_proxy":    s.proxy.Upstream(),
		})
	})

	mux.HandleFunc("GET /api/proxy/history", func(w http.ResponseWriter, r *http.Request) {
		qp := r.URL.Query()
		status, _ := strconv.Atoi(qp.Get("status"))
		inScopeOnly := qp.Get("in_scope") == "true" || qp.Get("in_scope") == "1"
		items := s.proxy.ListHistory(qp.Get("q"), qp.Get("method"), status, inScopeOnly)
		writeJSON(w, http.StatusOK, map[string]any{"items": items, "total": len(items)})
	})

	mux.HandleFunc("DELETE /api/proxy/history", func(w http.ResponseWriter, r *http.Request) {
		s.proxy.ClearHistory()
		writeJSON(w, http.StatusOK, map[string]bool{"ok": true})
	})

	mux.HandleFunc("GET /api/proxy/ca.crt", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/x-pem-file")
		w.Header().Set("Content-Disposition", "attachment; filename=\"crenel-root-ca.crt\"")
		w.WriteHeader(http.StatusOK)
		_, _ = w.Write(s.ca.certPEM)
	})

	mux.HandleFunc("GET /api/intercept", func(w http.ResponseWriter, r *http.Request) {
		items := s.proxy.ListIntercepts()
		writeJSON(w, http.StatusOK, map[string]any{"enabled": s.proxy.InterceptEnabled(), "items": items})
	})

	mux.HandleFunc("POST /api/intercept/{id}/decide", func(w http.ResponseWriter, r *http.Request) {
		id := r.PathValue("id")
		var dec InterceptDecision
		if err := json.NewDecoder(r.Body).Decode(&dec); err != nil {
			writeJSON(w, http.StatusBadRequest, map[string]string{"error": err.Error()})
			return
		}
		if dec.Action != "drop" {
			dec.Action = "forward"
		}
		ok := s.proxy.DecideIntercept(id, dec)
		if !ok {
			writeJSON(w, http.StatusNotFound, map[string]string{"error": "intercept item not found"})
			return
		}
		writeJSON(w, http.StatusOK, map[string]bool{"ok": true})
	})

	mux.HandleFunc("POST /api/intercept/forward-all", func(w http.ResponseWriter, r *http.Request) {
		n := s.proxy.ForwardAll()
		writeJSON(w, http.StatusOK, map[string]int{"forwarded": n})
	})

	mux.HandleFunc("POST /api/repeater/send", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			Scheme     string `json:"scheme"`
			Host       string `json:"host"`
			RawRequest string `json:"raw_request"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			writeJSON(w, http.StatusBadRequest, map[string]string{"error": err.Error()})
			return
		}
		msg, err := s.proxy.SendRepeater(req.Scheme, req.Host, req.RawRequest)
		if err != nil {
			code := http.StatusBadGateway
			if strings.Contains(err.Error(), "scope blocked") {
				code = http.StatusForbidden
			}
			writeJSON(w, code, map[string]string{"error": err.Error()})
			return
		}
		writeJSON(w, http.StatusOK, msg)
	})

	mux.HandleFunc("GET /api/runtimes", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, http.StatusOK, detectRuntimes())
	})

	mux.HandleFunc("GET /api/tools", func(w http.ResponseWriter, r *http.Request) {
		refresh := r.URL.Query().Get("refresh") == "true"
		var tools []ToolSpec
		if refresh {
			tools = s.tools.Refresh()
		} else {
			tools = s.tools.ListTools()
		}
		writeJSON(w, http.StatusOK, map[string]any{"tools": tools})
	})

	mux.HandleFunc("GET /api/jobs", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, http.StatusOK, map[string]any{"jobs": s.tools.ListJobs()})
	})

	mux.HandleFunc("POST /api/jobs", func(w http.ResponseWriter, r *http.Request) {
		var req JobOptions
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			writeJSON(w, http.StatusBadRequest, map[string]string{"error": err.Error()})
			return
		}
		job, err := s.tools.StartJobWithOptions(req, s.proxy.Scope())
		if err != nil {
			code := http.StatusBadRequest
			if strings.Contains(err.Error(), "scope gate blocked") {
				code = http.StatusForbidden
			}
			writeJSON(w, code, map[string]string{"error": err.Error()})
			return
		}
		writeJSON(w, http.StatusCreated, job)
	})

	mux.HandleFunc("GET /api/jobs/{id}", func(w http.ResponseWriter, r *http.Request) {
		j, ok := s.tools.GetJob(r.PathValue("id"))
		if !ok {
			writeJSON(w, http.StatusNotFound, map[string]string{"error": "job not found"})
			return
		}
		writeJSON(w, http.StatusOK, j)
	})

	cancelHandler := func(w http.ResponseWriter, r *http.Request) {
		if !s.tools.CancelJob(r.PathValue("id")) {
			writeJSON(w, http.StatusNotFound, map[string]string{"error": "job not found"})
			return
		}
		writeJSON(w, http.StatusOK, map[string]bool{"ok": true})
	}
	// Support both DELETE (Stage 4 §4 contract) and POST (legacy creneld caller).
	mux.HandleFunc("DELETE /api/jobs/{id}/cancel", cancelHandler)
	mux.HandleFunc("POST /api/jobs/{id}/cancel", cancelHandler)

	return mux
}

func main() {
	fabricAddr := os.Getenv("CRENEL_FABRIC_ADDR")
	if fabricAddr == "" {
		fabricAddr = "127.0.0.1:47822"
	}
	proxyAddr := os.Getenv("CRENEL_PROXY_ADDR")
	if proxyAddr == "" {
		proxyAddr = "127.0.0.1:8080"
	}

	ca, err := loadOrCreateCA(defaultCADir())
	if err != nil {
		log.Fatalf("failed to initialize local Root CA: %v", err)
	}
	scope := defaultScopePolicy()
	if scopeFile := strings.TrimSpace(os.Getenv("CRENEL_SCOPE_FILE")); scopeFile != "" {
		if loaded, err := loadScopePolicyFromFile(scopeFile); err == nil {
			scope = loaded
			log.Printf("loaded scope policy from %s (engagement: %s)", scopeFile, scope.EngagementName)
		} else {
			log.Printf("warning: failed to load CRENEL_SCOPE_FILE=%s (%v); using default loopback scope", scopeFile, err)
		}
	}
	proxy := newProxyEngine(proxyAddr, ca, scope)
	if err := proxy.Start(); err != nil {
		log.Printf("warning: proxy bind %s failed (%v); retrying on ephemeral loopback port", proxyAddr, err)
		proxy.addr = "127.0.0.1:0"
		if err2 := proxy.Start(); err2 != nil {
			log.Fatalf("failed to start proxy: %v", err2)
		}
	}
	defer proxy.Close()

	tools := newToolRunner()
	srv := &FabricServer{proxy: proxy, tools: tools, ca: ca}

	httpSrv := &http.Server{
		Addr:              fabricAddr,
		Handler:           srv.routes(),
		ReadHeaderTimeout: 15 * time.Second,
	}
	log.Printf("crenel-fabric-go listening on http://%s (MITM proxy: http://%s, CA: %s)", fabricAddr, proxy.Addr(), ca.certPath)
	if err := httpSrv.ListenAndServe(); err != nil && err != http.ErrServerClosed {
		log.Fatalf("fabric server error: %v", err)
	}
}
