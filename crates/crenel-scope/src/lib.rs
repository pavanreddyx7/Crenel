use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskTier {
    Passive,
    ActiveSafe,
    Intrusive,
    ExploitVerify,
}

impl RiskTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            RiskTier::Passive => "passive",
            RiskTier::ActiveSafe => "active_safe",
            RiskTier::Intrusive => "intrusive",
            RiskTier::ExploitVerify => "exploit_verify",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScopePolicy {
    #[serde(default = "default_engagement_name")]
    pub engagement_name: String,
    #[serde(default = "default_allowed_domains")]
    pub allowed_domains: Vec<String>,
    #[serde(default = "default_allowed_cidrs")]
    pub allowed_cidrs: Vec<String>,
    #[serde(default = "default_excluded_paths")]
    pub excluded_paths: Vec<String>,
    #[serde(default = "default_allowed_risk_tiers")]
    pub allowed_risk_tiers: Vec<RiskTier>,
    #[serde(default = "default_max_rps")]
    pub max_rps: u32,
    #[serde(default)]
    pub block_out_of_scope: bool,
}

fn default_engagement_name() -> String {
    "Local Lab Default".into()
}

fn default_allowed_domains() -> Vec<String> {
    vec![
        "localhost".into(),
        "127.0.0.1".into(),
        "::1".into(),
        "*.local".into(),
    ]
}

fn default_allowed_cidrs() -> Vec<String> {
    vec![
        "127.0.0.0/8".into(),
        "::1/128".into(),
    ]
}

fn default_excluded_paths() -> Vec<String> {
    vec!["/payments/live-charge".into(), "/admin/destroy".into()]
}

fn default_allowed_risk_tiers() -> Vec<RiskTier> {
    vec![RiskTier::Passive, RiskTier::ActiveSafe]
}

fn default_max_rps() -> u32 {
    5
}

impl Default for ScopePolicy {
    fn default() -> Self {
        Self {
            engagement_name: default_engagement_name(),
            allowed_domains: default_allowed_domains(),
            allowed_cidrs: default_allowed_cidrs(),
            excluded_paths: default_excluded_paths(),
            allowed_risk_tiers: default_allowed_risk_tiers(),
            max_rps: default_max_rps(),
            block_out_of_scope: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScopeDecision {
    pub allowed: bool,
    pub host: String,
    pub path: String,
    pub reason: String,
}

impl ScopePolicy {
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }

    /// Evaluates a URL or bare host/IP target against allowed domains, CIDRs,
    /// excluded path prefixes, and allowed risk tier.
    pub fn check_target(&self, target: &str, risk_tier: Option<RiskTier>) -> ScopeDecision {
        let trimmed = target.trim();
        let (host, path) = split_host_and_path(trimmed);

        if host.is_empty() {
            return ScopeDecision {
                allowed: false,
                host,
                path,
                reason: "empty target host".into(),
            };
        }

        if let Some(tier) = risk_tier {
            if !self.allowed_risk_tiers.contains(&tier) {
                return ScopeDecision {
                    allowed: false,
                    host,
                    path,
                    reason: format!(
                        "risk tier '{}' is not enabled in scope policy",
                        tier.as_str()
                    ),
                };
            }
        }

        let host_lower = host.to_ascii_lowercase();
        let domain_ok = self
            .allowed_domains
            .iter()
            .any(|pat| domain_matches(pat, &host_lower));

        let ip_ok = if let Ok(ip) = host_lower.parse::<IpAddr>() {
            self.allowed_cidrs.iter().any(|cidr| cidr_matches(cidr, ip))
        } else {
            false
        };

        if !domain_ok && !ip_ok {
            return ScopeDecision {
                allowed: false,
                host,
                path,
                reason: format!(
                    "target '{}' is outside allowed domains and CIDRs",
                    host_lower
                ),
            };
        }

        let path_norm = if path.is_empty() { "/" } else { path.as_str() };
        if let Some(ex) = self.excluded_paths.iter().find(|ex| {
            let e = ex.trim();
            !e.is_empty() && path_norm.starts_with(e)
        }) {
            return ScopeDecision {
                allowed: false,
                host,
                path: path_norm.to_string(),
                reason: format!("path '{}' matches excluded prefix '{}'", path_norm, ex),
            };
        }

        ScopeDecision {
            allowed: true,
            host,
            path: path_norm.to_string(),
            reason: "target matches active scope policy".into(),
        }
    }
}

pub fn split_host_and_path(raw: &str) -> (String, String) {
    let without_scheme = if let Some(idx) = raw.find("://") {
        &raw[idx + 3..]
    } else {
        raw
    };

    let (authority, path_part) = match without_scheme.find('/') {
        Some(idx) => (&without_scheme[..idx], &without_scheme[idx..]),
        None => (without_scheme, "/"),
    };

    // Strip userinfo if present (user:pass@host)
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host_port = host_port.split('?').next().unwrap_or(host_port);
    let host_port = host_port.split('#').next().unwrap_or(host_port);

    let host = if let Some(rest) = host_port.strip_prefix('[') {
        rest.split(']').next().unwrap_or(rest).to_string()
    } else if host_port.matches(':').count() == 1 {
        host_port.split(':').next().unwrap_or(host_port).to_string()
    } else {
        host_port.to_string()
    };

    let path = path_part
        .split('?')
        .next()
        .unwrap_or(path_part)
        .split('#')
        .next()
        .unwrap_or(path_part)
        .to_string();

    (host.trim().to_string(), path)
}

fn domain_matches(pattern: &str, host_lower: &str) -> bool {
    let p = pattern.trim().to_ascii_lowercase();
    if p.is_empty() {
        return false;
    }
    if p == host_lower {
        return true;
    }
    if let Some(suffix) = p.strip_prefix("*.") {
        // Require a dot boundary so *.example.com never matches evil-example.com
        if host_lower.ends_with(suffix) && host_lower.len() > suffix.len() {
            let prefix_len = host_lower.len() - suffix.len();
            return host_lower.as_bytes()[prefix_len - 1] == b'.';
        }
    }
    false
}

fn cidr_matches(cidr: &str, ip: IpAddr) -> bool {
    let trimmed = cidr.trim();
    let Some((base_str, bits_str)) = trimmed.split_once('/') else {
        return trimmed.parse::<IpAddr>().ok() == Some(ip);
    };
    let Ok(base) = base_str.parse::<IpAddr>() else {
        return false;
    };
    let Ok(prefix) = bits_str.parse::<u32>() else {
        return false;
    };
    match (base, ip) {
        (IpAddr::V4(b), IpAddr::V4(addr)) if prefix <= 32 => {
            ipv4_in_cidr(b, addr, prefix)
        }
        (IpAddr::V6(b), IpAddr::V6(addr)) if prefix <= 128 => {
            ipv6_in_cidr(b, addr, prefix)
        }
        _ => false,
    }
}

fn ipv4_in_cidr(base: Ipv4Addr, addr: Ipv4Addr, prefix: u32) -> bool {
    if prefix == 0 {
        return true;
    }
    let mask = u32::MAX << (32 - prefix);
    (u32::from(base) & mask) == (u32::from(addr) & mask)
}

fn ipv6_in_cidr(base: Ipv6Addr, addr: Ipv6Addr, prefix: u32) -> bool {
    if prefix == 0 {
        return true;
    }
    let mask = u128::MAX << (128 - prefix);
    (u128::from(base) & mask) == (u128::from(addr) & mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_domain_respects_dot_boundary() {
        let mut p = ScopePolicy::default();
        p.allowed_domains = vec!["*.example.com".into()];
        p.allowed_cidrs = vec![];
        assert!(p.check_target("https://api.example.com/v1", None).allowed);
        assert!(p.check_target("https://a.b.example.com/v1", None).allowed);
        assert!(!p.check_target("https://example.com/v1", None).allowed);
        assert!(!p.check_target("https://evil-example.com/v1", None).allowed);
    }

    #[test]
    fn cidr_and_excluded_paths_enforced() {
        let p = ScopePolicy {
            allowed_domains: vec!["juice.local".into()],
            allowed_cidrs: vec!["10.20.0.0/16".into(), "::1/128".into()],
            excluded_paths: vec!["/payments/live-charge".into()],
            allowed_risk_tiers: vec![RiskTier::Passive, RiskTier::ActiveSafe],
            ..ScopePolicy::default()
        };
        assert!(p.check_target("http://10.20.3.4:3000/api", Some(RiskTier::Passive)).allowed);
        assert!(!p.check_target("http://10.21.0.1/api", Some(RiskTier::Passive)).allowed);
        assert!(p.check_target("http://[::1]:8080/health", None).allowed);
        assert!(!p.check_target("https://juice.local/payments/live-charge?x=1", None).allowed);
        assert!(!p.check_target("https://juice.local/ok", Some(RiskTier::Intrusive)).allowed);
        assert!(!p.check_target("https://juice.local/ok", Some(RiskTier::ExploitVerify)).allowed);
    }

    #[test]
    fn strips_userinfo_and_ports() {
        let (h, path) = split_host_and_path("https://user:pw@api.test.local:8443/v2/items?a=1#top");
        assert_eq!(h, "api.test.local");
        assert_eq!(path, "/v2/items");
    }
}
