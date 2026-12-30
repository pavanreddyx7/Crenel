package main

import (
	"bytes"
	"context"
	"fmt"
	"io"
	"os"
	"os/exec"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

type ToolSpec struct {
	ID          string   `json:"id"`
	Name        string   `json:"name"`
	Binary      string   `json:"binary"`
	Category    string   `json:"category"` // recon | web | api | sast | secrets | cloud | network | binary
	RiskTier    string   `json:"risk_tier"`
	Description string   `json:"description"`
	VersionArgs []string `json:"-"`
	Installed   bool     `json:"installed"`
	Path        string   `json:"path,omitempty"`
	Version     string   `json:"version,omitempty"`
}

func baseCatalog() []ToolSpec {
	return []ToolSpec{
		{ID: "nmap", Name: "Nmap", Binary: "nmap", Category: "network", RiskTier: "active_safe", Description: "Port scanner and service/version detector", VersionArgs: []string{"--version"}},
		{ID: "subfinder", Name: "Subfinder", Binary: "subfinder", Category: "recon", RiskTier: "passive", Description: "Fast passive subdomain discovery", VersionArgs: []string{"-version"}},
		{ID: "amass", Name: "Amass", Binary: "amass", Category: "recon", RiskTier: "passive", Description: "Attack surface mapping and DNS enum", VersionArgs: []string{"-version"}},
		{ID: "dnsx", Name: "dnsx", Binary: "dnsx", Category: "recon", RiskTier: "passive", Description: "Fast DNS resolver and record toolkit", VersionArgs: []string{"-version"}},
		{ID: "httpx", Name: "httpx", Binary: "httpx", Category: "web", RiskTier: "active_safe", Description: "Multi-purpose HTTP prober & tech fingerprinter", VersionArgs: []string{"-version"}},
		{ID: "naabu", Name: "naabu", Binary: "naabu", Category: "network", RiskTier: "active_safe", Description: "Fast SYN/CONNECT port scanner", VersionArgs: []string{"-version"}},
		{ID: "nuclei", Name: "Nuclei", Binary: "nuclei", Category: "web", RiskTier: "active_safe", Description: "Template-based vulnerability scanner", VersionArgs: []string{"-version"}},
		{ID: "ffuf", Name: "ffuf", Binary: "ffuf", Category: "web", RiskTier: "intrusive", Description: "Fast web fuzzer for paths/params/vhosts", VersionArgs: []string{"-V"}},
		{ID: "gobuster", Name: "Gobuster", Binary: "gobuster", Category: "web", RiskTier: "intrusive", Description: "Directory/DNS/vhost brute-forcer", VersionArgs: []string{"version"}},
		{ID: "feroxbuster", Name: "Feroxbuster", Binary: "feroxbuster", Category: "web", RiskTier: "intrusive", Description: "Recursive content discovery scanner", VersionArgs: []string{"--version"}},
		{ID: "nikto", Name: "Nikto", Binary: "nikto", Category: "web", RiskTier: "intrusive", Description: "Web server misconfiguration scanner", VersionArgs: []string{"-Version"}},
		{ID: "sqlmap", Name: "sqlmap", Binary: "sqlmap", Category: "api", RiskTier: "exploit_verify", Description: "Automated SQL injection detection & verification", VersionArgs: []string{"--version"}},
		{ID: "whatweb", Name: "WhatWeb", Binary: "whatweb", Category: "recon", RiskTier: "active_safe", Description: "Web technology & CMS fingerprinter", VersionArgs: []string{"--version"}},
		{ID: "wafw00f", Name: "wafw00f", Binary: "wafw00f", Category: "recon", RiskTier: "active_safe", Description: "WAF detection & fingerprinting", VersionArgs: []string{"-V"}},
		{ID: "masscan", Name: "Masscan", Binary: "masscan", Category: "network", RiskTier: "intrusive", Description: "High-speed asynchronous TCP port scanner", VersionArgs: []string{"--version"}},
		{ID: "semgrep", Name: "Semgrep", Binary: "semgrep", Category: "sast", RiskTier: "passive", Description: "Static analysis & rule-based code scanner", VersionArgs: []string{"--version"}},
		{ID: "gitleaks", Name: "Gitleaks", Binary: "gitleaks", Category: "secrets", RiskTier: "passive", Description: "Git secret & credential leak scanner", VersionArgs: []string{"version"}},
		{ID: "trufflehog", Name: "TruffleHog", Binary: "trufflehog", Category: "secrets", RiskTier: "passive", Description: "Deep secret scanner with verification", VersionArgs: []string{"--version"}},
		{ID: "trivy", Name: "Trivy", Binary: "trivy", Category: "cloud", RiskTier: "passive", Description: "Container, IaC & dependency CVE scanner", VersionArgs: []string{"--version"}},
		{ID: "checkov", Name: "Checkov", Binary: "checkov", Category: "cloud", RiskTier: "passive", Description: "IaC security scanner for Terraform/K8s", VersionArgs: []string{"--version"}},
		{ID: "tshark", Name: "TShark", Binary: "tshark", Category: "network", RiskTier: "passive", Description: "Terminal packet capture & dissection", VersionArgs: []string{"-v"}},
		{ID: "radare2", Name: "radare2", Binary: "r2", Category: "binary", RiskTier: "passive", Description: "Reverse engineering & binary analysis", VersionArgs: []string{"-v"}},
		{ID: "hydra", Name: "Hydra", Binary: "hydra", Category: "network", RiskTier: "exploit_verify", Description: "Online login/protocol password auditor", VersionArgs: []string{"-h"}},
		{ID: "john", Name: "John the Ripper", Binary: "john", Category: "binary", RiskTier: "passive", Description: "Offline password hash auditor", VersionArgs: []string{"--list=build-info"}},
		{ID: "hashcat", Name: "Hashcat", Binary: "hashcat", Category: "binary", RiskTier: "passive", Description: "GPU-accelerated offline hash recovery", VersionArgs: []string{"--version"}},
		{ID: "curl", Name: "cURL", Binary: "curl", Category: "api", RiskTier: "active_safe", Description: "HTTP/API request & header inspector", VersionArgs: []string{"--version"}},
		{ID: "openssl", Name: "OpenSSL", Binary: "openssl", Category: "recon", RiskTier: "passive", Description: "TLS cert, cipher & X.509 inspector", VersionArgs: []string{"version"}},
	}
}

func isSudoWrapper(path string) bool {
	f, err := os.Open(path)
	if err != nil {
		return false
	}
	defer f.Close()
	buf := make([]byte, 4096)
	n, _ := io.ReadFull(f, buf)
	data := buf[:n]
	// Only inspect text scripts (skip ELF binaries)
	if len(data) >= 4 && data[0] == 0x7f && data[1] == 'E' && data[2] == 'L' && data[3] == 'F' {
		return false
	}
	return strings.HasPrefix(string(data), "#!") && strings.Contains(string(data), "sudo ")
}

func discoverTools() []ToolSpec {
	catalog := baseCatalog()
	for i := range catalog {
		path, err := exec.LookPath(catalog[i].Binary)
		if err != nil {
			continue
		}
		catalog[i].Installed = true
		catalog[i].Path = path
		if isSudoWrapper(path) {
			catalog[i].Version = "installed (kali wrapper)"
			continue
		}
		if len(catalog[i].VersionArgs) > 0 {
			ctx, cancel := context.WithTimeout(context.Background(), 900*time.Millisecond)
			cmd := exec.CommandContext(ctx, path, catalog[i].VersionArgs...)
			cmd.Stdin = nil
			cmd.WaitDelay = 400 * time.Millisecond
			cmd.Env = append(os.Environ(), "SUDO_ASKPASS=/bin/false", "DISPLAY=")
			out, _ := cmd.CombinedOutput()
			cancel()
			line := firstNonEmptyLine(string(out))
			if len(line) > 80 {
				line = line[:80]
			}
			catalog[i].Version = line
		}
	}
	return catalog
}

func firstNonEmptyLine(s string) string {
	for _, line := range strings.Split(s, "\n") {
		t := strings.TrimSpace(line)
		if t != "" {
			return t
		}
	}
	return ""
}

type ToolJob struct {
	ID         string `json:"id"`
	ToolID     string `json:"tool_id"`
	Binary     string `json:"binary"`
	Target     string `json:"target"`
	Args       []string `json:"args"`
	RiskTier   string `json:"risk_tier"`
	Status     string `json:"status"` // running | completed | failed | cancelled | blocked
	StartedAt  string `json:"started_at"`
	FinishedAt string `json:"finished_at,omitempty"`
	ExitCode   int    `json:"exit_code"`
	Output     string `json:"output"`
	cancel     context.CancelFunc
}

type ToolRunner struct {
	mu      sync.RWMutex
	tools   map[string]ToolSpec
	list    []ToolSpec
	jobs    []*ToolJob
	jobMap  map[string]*ToolJob
	nextSeq atomic.Int64
}

func newToolRunner() *ToolRunner {
	list := discoverTools()
	m := make(map[string]ToolSpec, len(list))
	for _, t := range list {
		m[t.ID] = t
	}
	return &ToolRunner{
		tools:  m,
		list:   list,
		jobs:   make([]*ToolJob, 0, 32),
		jobMap: make(map[string]*ToolJob),
	}
}

func (tr *ToolRunner) Refresh() []ToolSpec {
	list := discoverTools()
	m := make(map[string]ToolSpec, len(list))
	for _, t := range list {
		m[t.ID] = t
	}
	tr.mu.Lock()
	tr.tools = m
	tr.list = list
	tr.mu.Unlock()
	return list
}

func (tr *ToolRunner) ListTools() []ToolSpec {
	tr.mu.RLock()
	defer tr.mu.RUnlock()
	out := make([]ToolSpec, len(tr.list))
	copy(out, tr.list)
	return out
}

func (tr *ToolRunner) StartJob(toolID, target string, args []string, scope ScopePolicy) (*ToolJob, error) {
	tr.mu.RLock()
	spec, ok := tr.tools[toolID]
	tr.mu.RUnlock()
	if !ok {
		return nil, fmt.Errorf("unknown tool_id: %s", toolID)
	}
	if !spec.Installed {
		return nil, fmt.Errorf("tool '%s' is not installed on PATH", spec.Binary)
	}
	dec := scope.CheckTarget(target, spec.RiskTier)
	if !dec.Allowed {
		return nil, fmt.Errorf("scope gate blocked %s: %s", spec.ID, dec.Reason)
	}

	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Minute)
	id := fmt.Sprintf("job-%d", tr.nextSeq.Add(1))
	job := &ToolJob{
		ID:        id,
		ToolID:    spec.ID,
		Binary:    spec.Binary,
		Target:    target,
		Args:      args,
		RiskTier:  spec.RiskTier,
		Status:    "running",
		StartedAt: time.Now().UTC().Format(time.RFC3339),
		cancel:    cancel,
	}

	tr.mu.Lock()
	tr.jobs = append(tr.jobs, job)
	tr.jobMap[id] = job
	tr.mu.Unlock()

	go func() {
		defer cancel()
		// Direct exec without shell interpolation prevents command injection.
		cmd := exec.CommandContext(ctx, spec.Path, args...)
		cmd.Stdin = nil
		cmd.WaitDelay = 1 * time.Second
		var buf safeBuffer
		cmd.Stdout = &buf
		cmd.Stderr = &buf
		err := cmd.Run()

		tr.mu.Lock()
		defer tr.mu.Unlock()
		job.Output = buf.String()
		job.FinishedAt = time.Now().UTC().Format(time.RFC3339)
		if ctx.Err() == context.Canceled {
			job.Status = "cancelled"
			job.ExitCode = -1
		} else if err != nil {
			job.Status = "failed"
			if cmd.ProcessState != nil {
				job.ExitCode = cmd.ProcessState.ExitCode()
			} else {
				job.ExitCode = 1
			}
			if job.Output == "" {
				job.Output = err.Error()
			}
		} else {
			job.Status = "completed"
			job.ExitCode = 0
		}
	}()

	return tr.snapshot(job), nil
}

func (tr *ToolRunner) ListJobs() []ToolJob {
	tr.mu.RLock()
	defer tr.mu.RUnlock()
	out := make([]ToolJob, 0, len(tr.jobs))
	for i := len(tr.jobs) - 1; i >= 0; i-- {
		out = append(out, *tr.snapshot(tr.jobs[i]))
	}
	return out
}

func (tr *ToolRunner) GetJob(id string) (*ToolJob, bool) {
	tr.mu.RLock()
	defer tr.mu.RUnlock()
	j, ok := tr.jobMap[id]
	if !ok {
		return nil, false
	}
	return tr.snapshot(j), true
}

func (tr *ToolRunner) CancelJob(id string) bool {
	tr.mu.RLock()
	j, ok := tr.jobMap[id]
	tr.mu.RUnlock()
	if !ok || j.cancel == nil {
		return false
	}
	j.cancel()
	return true
}

func (tr *ToolRunner) snapshot(j *ToolJob) *ToolJob {
	c := *j
	c.cancel = nil
	return &c
}

type safeBuffer struct {
	mu  sync.Mutex
	buf bytes.Buffer
}

func (s *safeBuffer) Write(p []byte) (int, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	const maxLog = 128 * 1024
	if s.buf.Len() >= maxLog {
		return len(p), nil
	}
	if s.buf.Len()+len(p) > maxLog {
		p = p[:maxLog-s.buf.Len()]
	}
	return s.buf.Write(p)
}

func (s *safeBuffer) String() string {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.buf.String()
}
