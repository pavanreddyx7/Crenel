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
	Category    string   `json:"category"` // recon | web | api | sast | secrets | cloud | network | binary | ad | mobile | dfir
	RiskTier    string   `json:"risk_tier"`
	Parser      string   `json:"parser,omitempty"`
	DefaultArgs string   `json:"default_args,omitempty"`
	Description string   `json:"description"`
	VersionArgs []string `json:"-"`
	Installed   bool     `json:"installed"`
	Path        string   `json:"path,omitempty"`
	Version     string   `json:"version,omitempty"`
}

func baseCatalog() []ToolSpec {
	return []ToolSpec{
		{ID: "nmap", Name: "Nmap", Binary: "nmap", Category: "network", RiskTier: "active_safe", Parser: "nmap", DefaultArgs: "-sV -T3 -oX - {host}", Description: "Port scanner and service/version detector", VersionArgs: []string{"--version"}},
		{ID: "rustscan", Name: "RustScan", Binary: "rustscan", Category: "network", RiskTier: "active_safe", Parser: "text", DefaultArgs: "-a {host}", Description: "Fast port scanner feeding Nmap", VersionArgs: []string{"--version"}},
		{ID: "subfinder", Name: "Subfinder", Binary: "subfinder", Category: "recon", RiskTier: "passive", Parser: "text", DefaultArgs: "-d {host} -silent", Description: "Fast passive subdomain discovery", VersionArgs: []string{"-version"}},
		{ID: "amass", Name: "Amass", Binary: "amass", Category: "recon", RiskTier: "passive", Parser: "text", DefaultArgs: "enum -passive -d {host}", Description: "Attack surface mapping and DNS enum", VersionArgs: []string{"-version"}},
		{ID: "dnsx", Name: "dnsx", Binary: "dnsx", Category: "recon", RiskTier: "passive", Parser: "text", DefaultArgs: "-silent -a -cname", Description: "Fast DNS resolver and record toolkit", VersionArgs: []string{"-version"}},
		{ID: "dig", Name: "dig", Binary: "dig", Category: "recon", RiskTier: "passive", Parser: "text", DefaultArgs: "+short {host} ANY", Description: "DNS record, SPF & DMARC inspector", VersionArgs: []string{"-v"}},
		{ID: "whois", Name: "whois", Binary: "whois", Category: "recon", RiskTier: "passive", Parser: "text", DefaultArgs: "{host}", Description: "Domain registration & ASN lookup", VersionArgs: []string{"--version"}},
		{ID: "httpx", Name: "httpx", Binary: "httpx", Category: "web", RiskTier: "active_safe", Parser: "text", DefaultArgs: "-u {target} -status-code -title -tech-detect", Description: "Multi-purpose HTTP prober & tech fingerprinter", VersionArgs: []string{"-version"}},
		{ID: "katana", Name: "Katana", Binary: "katana", Category: "web", RiskTier: "active_safe", Parser: "text", DefaultArgs: "-u {target} -d 2 -silent", Description: "Next-gen web crawler and endpoint spider", VersionArgs: []string{"-version"}},
		{ID: "gau", Name: "gau", Binary: "gau", Category: "recon", RiskTier: "passive", Parser: "text", DefaultArgs: "{host}", Description: "Fetch archived URLs from AlienVault/Wayback", VersionArgs: []string{"--version"}},
		{ID: "waybackurls", Name: "waybackurls", Binary: "waybackurls", Category: "recon", RiskTier: "passive", Parser: "text", DefaultArgs: "{host}", Description: "Fetch URLs from Wayback Machine", VersionArgs: []string{"-h"}},
		{ID: "naabu", Name: "naabu", Binary: "naabu", Category: "network", RiskTier: "active_safe", Parser: "text", DefaultArgs: "-host {host} -silent", Description: "Fast SYN/CONNECT port scanner", VersionArgs: []string{"-version"}},
		{ID: "nuclei", Name: "Nuclei", Binary: "nuclei", Category: "web", RiskTier: "active_safe", Parser: "nuclei", DefaultArgs: "-u {target} -jsonl -silent", Description: "Template-based vulnerability scanner", VersionArgs: []string{"-version"}},
		{ID: "ffuf", Name: "ffuf", Binary: "ffuf", Category: "web", RiskTier: "intrusive", Parser: "ffuf", DefaultArgs: "-u {target}/FUZZ -of json", Description: "Fast web fuzzer for paths/params/vhosts", VersionArgs: []string{"-V"}},
		{ID: "gobuster", Name: "Gobuster", Binary: "gobuster", Category: "web", RiskTier: "intrusive", Parser: "text", DefaultArgs: "dir -u {target}", Description: "Directory/DNS/vhost brute-forcer", VersionArgs: []string{"version"}},
		{ID: "dirsearch", Name: "dirsearch", Binary: "dirsearch", Category: "web", RiskTier: "intrusive", Parser: "text", DefaultArgs: "-u {target}", Description: "Web path discovery scanner", VersionArgs: []string{"--version"}},
		{ID: "feroxbuster", Name: "Feroxbuster", Binary: "feroxbuster", Category: "web", RiskTier: "intrusive", Parser: "text", DefaultArgs: "-u {target} --silent", Description: "Recursive content discovery scanner", VersionArgs: []string{"--version"}},
		{ID: "dalfox", Name: "Dalfox", Binary: "dalfox", Category: "web", RiskTier: "intrusive", Parser: "text", DefaultArgs: "url {target}", Description: "Parameter analysis and XSS scanner", VersionArgs: []string{"version"}},
		{ID: "wpscan", Name: "WPScan", Binary: "wpscan", Category: "web", RiskTier: "active_safe", Parser: "text", DefaultArgs: "--url {target} --enumerate vp", Description: "WordPress security scanner", VersionArgs: []string{"--version"}},
		{ID: "arjun", Name: "Arjun", Binary: "arjun", Category: "api", RiskTier: "active_safe", Parser: "text", DefaultArgs: "-u {target}", Description: "HTTP parameter discovery suite", VersionArgs: []string{"--help"}},
		{ID: "nikto", Name: "Nikto", Binary: "nikto", Category: "web", RiskTier: "intrusive", Parser: "text", DefaultArgs: "-h {target}", Description: "Web server misconfiguration scanner", VersionArgs: []string{"-Version"}},
		{ID: "sqlmap", Name: "sqlmap", Binary: "sqlmap", Category: "api", RiskTier: "exploit_verify", Parser: "text", DefaultArgs: "--batch -u {target}", Description: "Automated SQL injection detection & verification", VersionArgs: []string{"--version"}},
		{ID: "whatweb", Name: "WhatWeb", Binary: "whatweb", Category: "recon", RiskTier: "active_safe", Parser: "text", DefaultArgs: "{target}", Description: "Web technology & CMS fingerprinter", VersionArgs: []string{"--version"}},
		{ID: "wafw00f", Name: "wafw00f", Binary: "wafw00f", Category: "recon", RiskTier: "active_safe", Parser: "text", DefaultArgs: "{target}", Description: "WAF detection & fingerprinting", VersionArgs: []string{"-V"}},
		{ID: "testssl", Name: "testssl.sh", Binary: "testssl", Category: "recon", RiskTier: "passive", Parser: "text", DefaultArgs: "--fast {host}", Description: "TLS/SSL cipher and protocol auditor", VersionArgs: []string{"--version"}},
		{ID: "sslyze", Name: "SSLyze", Binary: "sslyze", Category: "recon", RiskTier: "passive", Parser: "text", DefaultArgs: "{host}:443", Description: "Fast Python TLS/SSL analyzer", VersionArgs: []string{"--version"}},
		{ID: "masscan", Name: "Masscan", Binary: "masscan", Category: "network", RiskTier: "intrusive", Parser: "text", DefaultArgs: "-p80,443 {host}", Description: "High-speed asynchronous TCP port scanner", VersionArgs: []string{"--version"}},
		{ID: "semgrep", Name: "Semgrep", Binary: "semgrep", Category: "sast", RiskTier: "passive", Parser: "semgrep", DefaultArgs: "scan --json {target}", Description: "Static analysis & rule-based code scanner", VersionArgs: []string{"--version"}},
		{ID: "bandit", Name: "Bandit", Binary: "bandit", Category: "sast", RiskTier: "passive", Parser: "sarif", DefaultArgs: "-r {target} -f json", Description: "Python static security scanner", VersionArgs: []string{"--version"}},
		{ID: "osv-scanner", Name: "OSV-Scanner", Binary: "osv-scanner", Category: "sast", RiskTier: "passive", Parser: "sarif", DefaultArgs: "--format sarif {target}", Description: "Dependency vulnerability scanner (OSV.dev)", VersionArgs: []string{"--version"}},
		{ID: "pip-audit", Name: "pip-audit", Binary: "pip-audit", Category: "sast", RiskTier: "passive", Parser: "text", DefaultArgs: "-f json", Description: "Audit Python packages for CVEs", VersionArgs: []string{"--version"}},
		{ID: "gitleaks", Name: "Gitleaks", Binary: "gitleaks", Category: "secrets", RiskTier: "passive", Parser: "gitleaks", DefaultArgs: "detect --report-format json --no-banner", Description: "Git secret & credential leak scanner", VersionArgs: []string{"version"}},
		{ID: "trufflehog", Name: "TruffleHog", Binary: "trufflehog", Category: "secrets", RiskTier: "passive", Parser: "text", DefaultArgs: "filesystem . --json", Description: "Deep secret scanner with verification", VersionArgs: []string{"--version"}},
		{ID: "trivy", Name: "Trivy", Binary: "trivy", Category: "cloud", RiskTier: "passive", Parser: "trivy", DefaultArgs: "fs --format json {target}", Description: "Container, IaC & dependency CVE scanner", VersionArgs: []string{"--version"}},
		{ID: "checkov", Name: "Checkov", Binary: "checkov", Category: "cloud", RiskTier: "passive", Parser: "sarif", DefaultArgs: "-d {target} -o sarif", Description: "IaC security scanner for Terraform/K8s", VersionArgs: []string{"--version"}},
		{ID: "tshark", Name: "TShark", Binary: "tshark", Category: "network", RiskTier: "passive", Parser: "text", DefaultArgs: "-D", Description: "Terminal packet capture & dissection", VersionArgs: []string{"-v"}},
		{ID: "tcpdump", Name: "tcpdump", Binary: "tcpdump", Category: "network", RiskTier: "passive", Parser: "text", DefaultArgs: "-D", Description: "Command-line packet analyzer", VersionArgs: []string{"--version"}},
		{ID: "ncat", Name: "ncat", Binary: "ncat", Category: "network", RiskTier: "active_safe", Parser: "text", DefaultArgs: "-zv {host} 80", Description: "Nmap networking Swiss-army knife", VersionArgs: []string{"--version"}},
		{ID: "netexec", Name: "NetExec", Binary: "nxc", Category: "ad", RiskTier: "active_safe", Parser: "text", DefaultArgs: "smb {host}", Description: "Active Directory & network assessment suite", VersionArgs: []string{"--version"}},
		{ID: "smbclient", Name: "smbclient", Binary: "smbclient", Category: "ad", RiskTier: "active_safe", Parser: "text", DefaultArgs: "-L //{host} -N", Description: "SMB share inspection client", VersionArgs: []string{"--version"}},
		{ID: "smbmap", Name: "SMBMap", Binary: "smbmap", Category: "ad", RiskTier: "active_safe", Parser: "text", DefaultArgs: "-H {host}", Description: "Enumerate SMB share permissions", VersionArgs: []string{"-h"}},
		{ID: "snmpwalk", Name: "snmpwalk", Binary: "snmpwalk", Category: "network", RiskTier: "active_safe", Parser: "text", DefaultArgs: "-v2c -c public {host}", Description: "SNMP tree inspector for network devices", VersionArgs: []string{"-V"}},
		{ID: "ldapsearch", Name: "ldapsearch", Binary: "ldapsearch", Category: "ad", RiskTier: "passive", Parser: "text", DefaultArgs: "-x -H ldap://{host} -s base", Description: "LDAP directory query client", VersionArgs: []string{"-VV"}},
		{ID: "jadx", Name: "jadx", Binary: "jadx", Category: "mobile", RiskTier: "passive", Parser: "text", DefaultArgs: "--version", Description: "Android APK to Java decompiler", VersionArgs: []string{"--version"}},
		{ID: "apktool", Name: "apktool", Binary: "apktool", Category: "mobile", RiskTier: "passive", Parser: "text", DefaultArgs: "--version", Description: "Decode Android APK manifests & resources", VersionArgs: []string{"--version"}},
		{ID: "checksec", Name: "checksec", Binary: "checksec", Category: "binary", RiskTier: "passive", Parser: "text", DefaultArgs: "--version", Description: "Check ELF hardening flags (RELRO/NX/PIE)", VersionArgs: []string{"--version"}},
		{ID: "binwalk", Name: "Binwalk", Binary: "binwalk", Category: "binary", RiskTier: "passive", Parser: "text", DefaultArgs: "--version", Description: "Firmware analysis and extraction tool", VersionArgs: []string{"--version"}},
		{ID: "radare2", Name: "radare2", Binary: "r2", Category: "binary", RiskTier: "passive", Parser: "text", DefaultArgs: "-v", Description: "Reverse engineering & binary analysis", VersionArgs: []string{"-v"}},
		{ID: "yara", Name: "YARA", Binary: "yara", Category: "dfir", RiskTier: "passive", Parser: "text", DefaultArgs: "--version", Description: "Pattern matcher for malware & IOC hunting", VersionArgs: []string{"--version"}},
		{ID: "lynis", Name: "Lynis", Binary: "lynis", Category: "dfir", RiskTier: "passive", Parser: "text", DefaultArgs: "audit system --quick", Description: "Linux hardening & compliance auditor", VersionArgs: []string{"show", "version"}},
		{ID: "exiftool", Name: "ExifTool", Binary: "exiftool", Category: "dfir", RiskTier: "passive", Parser: "text", DefaultArgs: "-ver", Description: "Document & media metadata inspector", VersionArgs: []string{"-ver"}},
		{ID: "hydra", Name: "Hydra", Binary: "hydra", Category: "network", RiskTier: "exploit_verify", Parser: "text", DefaultArgs: "-h", Description: "Online login/protocol password auditor", VersionArgs: []string{"-h"}},
		{ID: "john", Name: "John the Ripper", Binary: "john", Category: "binary", RiskTier: "passive", Parser: "text", DefaultArgs: "--list=build-info", Description: "Offline password hash auditor", VersionArgs: []string{"--list=build-info"}},
		{ID: "hashcat", Name: "Hashcat", Binary: "hashcat", Category: "binary", RiskTier: "passive", Parser: "text", DefaultArgs: "--version", Description: "GPU-accelerated offline hash recovery", VersionArgs: []string{"--version"}},
		{ID: "jq", Name: "jq", Binary: "jq", Category: "recon", RiskTier: "passive", Parser: "text", DefaultArgs: "--version", Description: "JSON processor for scanner pipelines", VersionArgs: []string{"--version"}},
		{ID: "curl", Name: "cURL", Binary: "curl", Category: "api", RiskTier: "active_safe", Parser: "text", DefaultArgs: "-i -s {target}", Description: "HTTP/API request & header inspector", VersionArgs: []string{"--version"}},
		{ID: "openssl", Name: "OpenSSL", Binary: "openssl", Category: "recon", RiskTier: "passive", Parser: "text", DefaultArgs: "version", Description: "TLS cert, cipher & X.509 inspector", VersionArgs: []string{"version"}},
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
