package main

import (
	"fmt"
	"net/netip"
	"net/url"
	"slices"
	"strings"
)

type ScopePolicy struct {
	EngagementName   string   `json:"engagement_name"`
	AllowedDomains   []string `json:"allowed_domains"`
	AllowedCIDRs     []string `json:"allowed_cidrs"`
	ExcludedPaths    []string `json:"excluded_paths"`
	AllowedRiskTiers []string `json:"allowed_risk_tiers"`
	MaxRPS           int      `json:"max_rps"`
	BlockOutOfScope  bool     `json:"block_out_of_scope"`
}

type ScopeDecision struct {
	Allowed bool   `json:"allowed"`
	Host    string `json:"host"`
	Path    string `json:"path"`
	Reason  string `json:"reason"`
}

func defaultScopePolicy() ScopePolicy {
	return ScopePolicy{
		EngagementName:   "Local Lab Default",
		AllowedDomains:   []string{"localhost", "127.0.0.1", "::1", "*.local"},
		AllowedCIDRs:     []string{"127.0.0.0/8", "::1/128"},
		ExcludedPaths:    []string{"/payments/live-charge", "/admin/destroy"},
		AllowedRiskTiers: []string{"passive", "active_safe"},
		MaxRPS:           5,
		BlockOutOfScope:  false,
	}
}

func (p ScopePolicy) CheckTarget(target, riskTier string) ScopeDecision {
	host, path := splitHostPath(strings.TrimSpace(target))
	if host == "" {
		return ScopeDecision{Allowed: false, Host: host, Path: path, Reason: "empty target host"}
	}
	if riskTier != "" && len(p.AllowedRiskTiers) > 0 && !slices.Contains(p.AllowedRiskTiers, riskTier) {
		return ScopeDecision{
			Allowed: false,
			Host:    host,
			Path:    path,
			Reason:  fmt.Sprintf("risk tier '%s' is not enabled in scope policy", riskTier),
		}
	}

	hostLower := strings.ToLower(host)
	domainOK := false
	for _, pat := range p.AllowedDomains {
		if domainMatches(pat, hostLower) {
			domainOK = true
			break
		}
	}

	ipOK := false
	if addr, err := netip.ParseAddr(hostLower); err == nil {
		for _, cidr := range p.AllowedCIDRs {
			if prefix, err := netip.ParsePrefix(strings.TrimSpace(cidr)); err == nil && prefix.Contains(addr) {
				ipOK = true
				break
			}
		}
	}

	if !domainOK && !ipOK {
		return ScopeDecision{
			Allowed: false,
			Host:    host,
			Path:    path,
			Reason:  fmt.Sprintf("target '%s' is outside allowed domains and CIDRs", hostLower),
		}
	}

	if path == "" {
		path = "/"
	}
	for _, ex := range p.ExcludedPaths {
		e := strings.TrimSpace(ex)
		if e != "" && strings.HasPrefix(path, e) {
			return ScopeDecision{
				Allowed: false,
				Host:    host,
				Path:    path,
				Reason:  fmt.Sprintf("path '%s' matches excluded prefix '%s'", path, e),
			}
		}
	}

	return ScopeDecision{Allowed: true, Host: host, Path: path, Reason: "target matches active scope policy"}
}

func splitHostPath(raw string) (string, string) {
	if strings.Contains(raw, "://") {
		if u, err := url.Parse(raw); err == nil {
			path := u.Path
			if path == "" {
				path = "/"
			}
			return u.Hostname(), path
		}
	}
	u, err := url.Parse("http://" + raw)
	if err == nil {
		path := u.Path
		if path == "" {
			path = "/"
		}
		return u.Hostname(), path
	}
	return raw, "/"
}

func domainMatches(pattern, hostLower string) bool {
	p := strings.ToLower(strings.TrimSpace(pattern))
	if p == "" {
		return false
	}
	if p == hostLower {
		return true
	}
	if strings.HasPrefix(p, "*.") {
		suffix := p[2:]
		if strings.HasSuffix(hostLower, suffix) && len(hostLower) > len(suffix) {
			return hostLower[len(hostLower)-len(suffix)-1] == '.'
		}
	}
	return false
}
