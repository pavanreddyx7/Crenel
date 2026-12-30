use std::fs;
use std::path::Path;

use chrono::Utc;
use crenel_scope::RiskTier;
use crenel_storage::{FindingRecord, GraphEdge};
use serde::{Deserialize, Serialize};

pub mod integrity;
pub mod parsers;
pub mod router;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub frameworks: Vec<String>,
    pub recommended_tools: Vec<String>,
    pub max_rps: u32,
    pub allowed_risk_tiers: Vec<RiskTier>,
    pub focus_areas: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileSuggestion {
    pub profile_id: String,
    pub name: String,
    pub confidence: u8, // 0..=100
    pub matched_signals: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityAgentPreset {
    pub id: String,
    pub role: String,
    pub model_hint: String,
    pub risk_tier: String,
    pub workspace_mode: String,
    pub description: String,
    pub prompt: String,
}

pub fn builtin_profiles() -> Vec<SecurityProfile> {
    vec![
        SecurityProfile {
            id: "fintech".into(),
            name: "Fintech / Banking".into(),
            description: "Low-RPS, non-destructive profile tuned for payments, ledgers, idempotency, race conditions, and PCI-DSS v4 audits.".into(),
            frameworks: vec!["PCI-DSS v4".into(), "OWASP ASVS L2/L3".into(), "OWASP API Top 10".into(), "SOC 2".into()],
            recommended_tools: vec!["httpx".into(), "nuclei".into(), "semgrep".into(), "gitleaks".into(), "trivy".into(), "curl".into()],
            max_rps: 2,
            allowed_risk_tiers: vec![RiskTier::Passive, RiskTier::ActiveSafe],
            focus_areas: vec!["Idempotency & double-spend".into(), "BOLA/IDOR on accounts".into(), "JWT/OAuth scopes".into(), "Secrets & webhook HMAC".into()],
        },
        SecurityProfile {
            id: "web_app".into(),
            name: "SaaS Web App".into(),
            description: "Full-stack web assessment covering auth, sessions, XSS, CSRF, SSRF, file uploads, and dependencies.".into(),
            frameworks: vec!["OWASP Top 10".into(), "OWASP ASVS L2".into(), "CWE Top 25".into()],
            recommended_tools: vec!["subfinder".into(), "httpx".into(), "whatweb".into(), "wafw00f".into(), "nuclei".into(), "semgrep".into()],
            max_rps: 5,
            allowed_risk_tiers: vec![RiskTier::Passive, RiskTier::ActiveSafe],
            focus_areas: vec!["Auth & session lifecycle".into(), "XSS / CSRF / CORS".into(), "SSRF & path traversal".into(), "Supply chain CVEs".into()],
        },
        SecurityProfile {
            id: "api_first".into(),
            name: "API-First (REST / GraphQL)".into(),
            description: "Focused on OpenAPI/GraphQL schemas, object-level authorization, mass assignment, and rate limits.".into(),
            frameworks: vec!["OWASP API Top 10".into(), "OAuth 2.1 BCP".into()],
            recommended_tools: vec!["httpx".into(), "curl".into(), "nuclei".into(), "semgrep".into(), "gitleaks".into()],
            max_rps: 5,
            allowed_risk_tiers: vec![RiskTier::Passive, RiskTier::ActiveSafe],
            focus_areas: vec!["BOLA / BFLA".into(), "Mass assignment".into(), "GraphQL introspection & depth".into(), "Token validation".into()],
        },
        SecurityProfile {
            id: "cloud_k8s".into(),
            name: "Cloud & Kubernetes".into(),
            description: "IaC, container images, IAM least-privilege, RBAC, secrets, and network policy assessment.".into(),
            frameworks: vec!["CIS Benchmarks".into(), "SOC 2".into(), "ISO 27001".into()],
            recommended_tools: vec!["trivy".into(), "checkov".into(), "gitleaks".into(), "trufflehog".into(), "semgrep".into()],
            max_rps: 5,
            allowed_risk_tiers: vec![RiskTier::Passive, RiskTier::ActiveSafe],
            focus_areas: vec!["Terraform / K8s manifests".into(), "Container CVEs".into(), "IAM wildcards".into(), "Exposed storage/metadata".into()],
        },
        SecurityProfile {
            id: "ad_internal".into(),
            name: "Enterprise AD / Internal".into(),
            description: "Internal network segmentation, exposed services, identity paths, and lateral-movement hardening.".into(),
            frameworks: vec!["MITRE ATT&CK".into(), "CIS Controls v8".into()],
            recommended_tools: vec!["nmap".into(), "naabu".into(), "tshark".into(), "openssl".into()],
            max_rps: 4,
            allowed_risk_tiers: vec![RiskTier::Passive, RiskTier::ActiveSafe],
            focus_areas: vec!["Service inventory".into(), "TLS & weak ciphers".into(), "Segmentation gaps".into(), "Privilege escalation paths".into()],
        },
        SecurityProfile {
            id: "blue_team".into(),
            name: "Blue Team / Hardening".into(),
            description: "Defensive verification, passive telemetry, secret hygiene, patching, and remediation validation.".into(),
            frameworks: vec!["MITRE D3FEND".into(), "CIS Benchmarks".into(), "ISO 27001".into()],
            recommended_tools: vec!["trivy".into(), "semgrep".into(), "gitleaks".into(), "checkov".into(), "tshark".into(), "openssl".into()],
            max_rps: 2,
            allowed_risk_tiers: vec![RiskTier::Passive],
            focus_areas: vec!["Hardening drift".into(), "Secret leak cleanup".into(), "Patch & CVE tracking".into(), "Detection rule coverage".into()],
        },
    ]
}

pub fn builtin_agent_presets() -> Vec<SecurityAgentPreset> {
    vec![
        SecurityAgentPreset {
            id: "lead".into(), role: "Engagement Lead".into(), model_hint: "anthropic".into(),
            risk_tier: "passive".into(), workspace_mode: "inherit".into(),
            description: "Plans scope-safe assessments, coordinates subagents, and synthesizes findings.".into(),
            prompt: "Act as Engagement Lead. Review scope, split work cleanly across recon, API, SAST, and report tracks, and avoid noisy scans.".into(),
        },
        SecurityAgentPreset {
            id: "recon".into(), role: "Recon & ASM Agent".into(), model_hint: "openai".into(),
            risk_tier: "passive".into(), workspace_mode: "inherit".into(),
            description: "Maps subdomains, exposed services, TLS posture, and tech stack inside scope.".into(),
            prompt: "Perform strictly in-scope asset discovery and technology fingerprinting; record hosts, ports, and TLS observations.".into(),
        },
        SecurityAgentPreset {
            id: "web_api".into(), role: "Web & API Agent".into(), model_hint: "anthropic".into(),
            risk_tier: "active_safe".into(), workspace_mode: "inherit".into(),
            description: "Reviews HTTP history, auth headers, CORS, CSRF, BOLA/IDOR, and input handling.".into(),
            prompt: "Inspect captured HTTP traffic and endpoints for auth flaws, BOLA/IDOR, CORS/CSRF issues, and missing security headers.".into(),
        },
        SecurityAgentPreset {
            id: "fintech".into(), role: "Fintech Logic Agent".into(), model_hint: "anthropic".into(),
            risk_tier: "active_safe".into(), workspace_mode: "inherit".into(),
            description: "Checks payment flows, idempotency keys, race conditions, and ledger integrity.".into(),
            prompt: "Audit financial/transaction flows for idempotency gaps, race conditions, decimal rounding errors, and webhook HMAC bypasses.".into(),
        },
        SecurityAgentPreset {
            id: "sast".into(), role: "SAST & Secrets Agent".into(), model_hint: "deepseek".into(),
            risk_tier: "passive".into(), workspace_mode: "share".into(),
            description: "Scans codebases and Git history for vulnerabilities, hardcoded keys, and CVEs.".into(),
            prompt: "Review source code for injection flaws, weak crypto, auth bypasses, hardcoded secrets, and vulnerable dependencies.".into(),
        },
        SecurityAgentPreset {
            id: "cloud".into(), role: "Cloud & K8s Agent".into(), model_hint: "gemini".into(),
            risk_tier: "passive".into(), workspace_mode: "inherit".into(),
            description: "Audits Terraform, Kubernetes manifests, IAM policies, and container images.".into(),
            prompt: "Audit IaC, Dockerfiles, Kubernetes YAML, and IAM policies for overly permissive roles, exposed services, and root containers.".into(),
        },
        SecurityAgentPreset {
            id: "exploit_verify".into(), role: "Exploit Verifier (HITL)".into(), model_hint: "anthropic".into(),
            risk_tier: "exploit_verify".into(), workspace_mode: "inherit".into(),
            description: "Minimal proof-of-concept verification gated behind explicit human approval.".into(),
            prompt: "Design minimal, non-destructive PoC verification steps only. Pause for human approval before executing any intrusive step.".into(),
        },
        SecurityAgentPreset {
            id: "blue_team".into(), role: "Blue Team & Hardening".into(), model_hint: "openai".into(),
            risk_tier: "passive".into(), workspace_mode: "share".into(),
            description: "Drafts defensive patches, CSP/security headers, and detection guidance.".into(),
            prompt: "Convert confirmed findings into minimal code fixes, hardened config diffs, and detection rules.".into(),
        },
        SecurityAgentPreset {
            id: "triage".into(), role: "Triage & Attack-Chain".into(), model_hint: "gemini".into(),
            risk_tier: "passive".into(), workspace_mode: "inherit".into(),
            description: "Deduplicates findings, scores CVSS, and links multi-step attack paths.".into(),
            prompt: "Deduplicate candidate findings, verify severity/CWE/OWASP tags, and propose attack-chain graph edges.".into(),
        },
        SecurityAgentPreset {
            id: "report".into(), role: "Report & Compliance".into(), model_hint: "openai".into(),
            risk_tier: "passive".into(), workspace_mode: "inherit".into(),
            description: "Generates Executive Summary, PCI-DSS/OWASP crosswalks, and SARIF exports.".into(),
            prompt: "Produce an executive-ready security report mapping confirmed findings to OWASP, PCI-DSS v4, and remediation owners.".into(),
        },
        SecurityAgentPreset {
            id: "browser".into(), role: "Browser Automation".into(), model_hint: "gemini".into(),
            risk_tier: "active_safe".into(), workspace_mode: "inherit".into(),
            description: "Drives the controlled Browser panel through the local MITM proxy.".into(),
            prompt: "Walk authorized UI flows through the local proxy while watching for auth redirects, cookies, and API calls.".into(),
        },
    ]
}

/// Passively fingerprints a workspace directory and optional target string to
/// recommend the best-matching Domain Security Profile.
pub fn suggest_profile(workspace_path: &Path, target_hint: &str) -> Vec<ProfileSuggestion> {
    let mut scores: std::collections::HashMap<&str, (u8, Vec<String>)> =
        std::collections::HashMap::new();
    for p in builtin_profiles() {
        let key: &'static str = match p.id.as_str() {
            "fintech" => "fintech",
            "web_app" => "web_app",
            "api_first" => "api_first",
            "cloud_k8s" => "cloud_k8s",
            "ad_internal" => "ad_internal",
            _ => "blue_team",
        };
        scores.insert(key, (10, Vec::new()));
    }

    let bump = |map: &mut std::collections::HashMap<&str, (u8, Vec<String>)>,
                id: &str,
                pts: u8,
                signal: &str| {
        if let Some(entry) = map.get_mut(id) {
            entry.0 = entry.0.saturating_add(pts).min(99);
            if !entry.1.iter().any(|s| s == signal) {
                entry.1.push(signal.to_string());
            }
        }
    };

    let hint_lower = target_hint.to_ascii_lowercase();
    for kw in ["pay", "bank", "ledger", "stripe", "fintech", "wallet", "pci"] {
        if hint_lower.contains(kw) {
            bump(&mut scores, "fintech", 25, &format!("target contains '{kw}'"));
        }
    }
    for kw in ["api", "graphql", "rest", "swagger", "openapi", "v1"] {
        if hint_lower.contains(kw) {
            bump(&mut scores, "api_first", 20, &format!("target contains '{kw}'"));
        }
    }
    for kw in ["k8s", "kube", "cloud", "aws", "gcp", "azure", "terraform"] {
        if hint_lower.contains(kw) {
            bump(&mut scores, "cloud_k8s", 20, &format!("target contains '{kw}'"));
        }
    }

    if let Ok(rd) = fs::read_dir(workspace_path) {
        for entry in rd.flatten().take(200) {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name == "package.json" || name == "index.html" || name == "vite.config.ts" {
                bump(&mut scores, "web_app", 22, &format!("found {name}"));
            }
            if name.contains("openapi") || name.contains("swagger") || name.ends_with(".graphql") {
                bump(&mut scores, "api_first", 30, &format!("found {name}"));
            }
            if name == "dockerfile" || name.ends_with(".tf") || name == "k8s" || name == "helm" || name.contains("docker-compose") {
                bump(&mut scores, "cloud_k8s", 25, &format!("found {name}"));
            }
            if name.contains("payment") || name.contains("ledger") || name.contains("stripe") || name.contains("pci") {
                bump(&mut scores, "fintech", 30, &format!("found {name}"));
            }
            if name == "cargo.toml" || name == "go.mod" || name == "pom.xml" || name == "pyproject.toml" {
                bump(&mut scores, "blue_team", 15, &format!("found {name}"));
                bump(&mut scores, "api_first", 10, &format!("found {name}"));
            }
            if name.contains("sigma") || name.contains("yara") || name.contains("hardening") {
                bump(&mut scores, "blue_team", 30, &format!("found {name}"));
            }
        }
    }

    let names: std::collections::HashMap<String, String> = builtin_profiles()
        .into_iter()
        .map(|p| (p.id, p.name))
        .collect();

    let mut out: Vec<ProfileSuggestion> = scores
        .into_iter()
        .map(|(id, (confidence, matched_signals))| ProfileSuggestion {
            profile_id: id.to_string(),
            name: names.get(id).cloned().unwrap_or_else(|| id.to_string()),
            confidence,
            matched_signals,
        })
        .collect();
    out.sort_by(|a, b| b.confidence.cmp(&a.confidence));
    out
}

fn sarif_level(sev: &str) -> &'static str {
    match sev {
        "critical" | "high" => "error",
        "medium" => "warning",
        _ => "note",
    }
}

pub fn to_sarif(findings: &[FindingRecord]) -> serde_json::Value {
    let rules: Vec<serde_json::Value> = findings
        .iter()
        .map(|f| {
            serde_json::json!({
                "id": if f.cwe.is_empty() { f.fingerprint[..12].to_string() } else { f.cwe.clone() },
                "name": f.title,
                "shortDescription": { "text": f.title },
                "help": { "text": f.remediation },
                "properties": {
                    "severity": f.severity,
                    "cvss": f.cvss,
                    "owasp": f.owasp,
                    "status": f.status
                }
            })
        })
        .collect();

    let results: Vec<serde_json::Value> = findings
        .iter()
        .map(|f| {
            serde_json::json!({
                "ruleId": if f.cwe.is_empty() { f.fingerprint[..12].to_string() } else { f.cwe.clone() },
                "level": sarif_level(&f.severity),
                "message": { "text": format!("{} ({})", f.title, f.severity.to_uppercase()) },
                "locations": [{
                    "physicalLocation": {
                        "artifactLocation": {
                            "uri": if f.endpoint.is_empty() { f.asset.clone() } else { format!("{}{}", f.asset, f.endpoint) }
                        }
                    }
                }],
                "partialFingerprints": {
                    "crenelSha256": f.fingerprint
                }
            })
        })
        .collect();

    serde_json::json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "Crenel Security Workbench",
                    "version": "2.0.0-s2",
                    "rules": rules
                }
            },
            "results": results
        }]
    })
}

pub fn to_mermaid_graph(edges: &[GraphEdge], findings: &[FindingRecord]) -> String {
    let mut out = String::from("flowchart LR\n");
    let san = |s: &str| s.replace('"', "'").replace('\n', " ");
    if edges.is_empty() && findings.is_empty() {
        out.push_str("  empty[\"No assets or attack-path edges recorded yet\"]\n");
        return out;
    }
    let id_safe = |s: &str| -> String {
        let cleaned: String = s
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .take(18)
            .collect();
        format!("n_{cleaned}")
    };
    for e in edges {
        out.push_str(&format!(
            "  {}[\"{}\"] -->|\"{}\"| {}[\"{}\"]\n",
            id_safe(&e.src_id),
            san(&e.src_label),
            san(&e.relation),
            id_safe(&e.dst_id),
            san(&e.dst_label)
        ));
    }
    for f in findings.iter().take(20) {
        if !edges.iter().any(|e| e.dst_id == f.id || e.src_id == f.id) {
            out.push_str(&format!(
                "  {}[\"[{}] {}\"]\n",
                id_safe(&f.id),
                f.severity.to_uppercase(),
                san(&f.title)
            ));
        }
    }
    out
}

pub fn to_markdown_report(
    profile_id: Option<&str>,
    findings: &[FindingRecord],
    edges: &[GraphEdge],
) -> String {
    let profile = builtin_profiles()
        .into_iter()
        .find(|p| Some(p.id.as_str()) == profile_id)
        .unwrap_or_else(|| builtin_profiles().remove(1));

    let count = |sev: &str| findings.iter().filter(|f| f.severity == sev).count();
    let mut md = format!(
        "# Crenel Security Assessment Report\n\n\
         - **Generated:** {}\n\
         - **Profile:** {} (`{}`)\n\
         - **Compliance Frameworks:** {}\n\
         - **Total Findings:** {} (Critical: {}, High: {}, Medium: {}, Low: {}, Info: {})\n\n\
         ## Findings Matrix\n\n\
         | Severity | Status | Title | Asset / Endpoint | CWE / OWASP | CVSS |\n\
         | :--- | :--- | :--- | :--- | :--- | ---: |\n",
        Utc::now().to_rfc3339(),
        profile.name,
        profile.id,
        profile.frameworks.join(", "),
        findings.len(),
        count("critical"),
        count("high"),
        count("medium"),
        count("low"),
        count("info")
    );

    for f in findings {
        md.push_str(&format!(
            "| **{}** | `{}` | {} | `{}{}` | {} {} | {:.1} |\n",
            f.severity.to_uppercase(),
            f.status,
            f.title.replace('|', "\\|"),
            f.asset,
            f.endpoint,
            f.cwe,
            f.owasp,
            f.cvss
        ));
    }

    md.push_str("\n## Attack-Path Graph\n\n```mermaid\n");
    md.push_str(&to_mermaid_graph(edges, findings));
    md.push_str("```\n\n## Remediation Checklist\n\n");
    for f in findings {
        if !f.remediation.trim().is_empty() {
            md.push_str(&format!("- **[{}] {}:** {}\n", f.severity.to_uppercase(), f.title, f.remediation));
        }
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_finding() -> FindingRecord {
        FindingRecord {
            id: "f-1".into(),
            fingerprint: "abcdef0123456789abcdef0123456789".into(),
            title: "Weak JWT Secret".into(),
            severity: "high".into(),
            cvss: 8.2,
            cwe: "CWE-798".into(),
            owasp: "A07:2021".into(),
            status: "confirmed".into(),
            asset: "api.local".into(),
            endpoint: "/auth/token".into(),
            tool_source: "repeater".into(),
            evidence: "HS256 secret cracked".into(),
            remediation: "Rotate to RS256 / 256-bit secret".into(),
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn profile_suggestion_detects_fintech_and_sarif_is_valid() {
        let s = suggest_profile(Path::new("/nonexistent"), "https://payments.bank.local/api");
        assert_eq!(s[0].profile_id, "fintech");
        assert!(s[0].confidence >= 50);

        let f = sample_finding();
        let sarif = to_sarif(&[f.clone()]);
        assert_eq!(sarif["version"], "2.1.0");
        assert_eq!(sarif["runs"][0]["results"][0]["level"], "error");

        let md = to_markdown_report(Some("fintech"), &[f], &[]);
        assert!(md.contains("PCI-DSS v4"));
        assert!(md.contains("```mermaid"));
    }
}
