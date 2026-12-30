use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolManifest {
    pub id: String,
    pub name: String,
    pub binary: String,
    pub category: String,
    pub risk_tier: String,
    #[serde(default)]
    pub profiles: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub parser: String,
    pub description: String,
    #[serde(default)]
    pub example_args: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutedTool {
    pub score: f32,
    #[serde(flatten)]
    pub manifest: ToolManifest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouterResponse {
    pub category_index: BTreeMap<String, usize>,
    pub matched_total: usize,
    pub tools: Vec<RoutedTool>,
}

pub fn load_catalog(catalog_dir: &Path) -> Vec<ToolManifest> {
    let mut all = Vec::new();
    let tools_dir = catalog_dir.join("tools");
    if let Ok(rd) = fs::read_dir(&tools_dir) {
        let mut paths: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            if p.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&p) {
                if let Ok(list) = serde_json::from_str::<Vec<ToolManifest>>(&raw) {
                    all.extend(list);
                } else if let Ok(single) = serde_json::from_str::<ToolManifest>(&raw) {
                    all.push(single);
                }
            }
        }
    }
    if all.is_empty() {
        return fallback_catalog();
    }
    all
}

pub fn category_index(catalog: &[ToolManifest]) -> BTreeMap<String, usize> {
    let mut idx = BTreeMap::new();
    for t in catalog {
        *idx.entry(t.category.clone()).or_insert(0) += 1;
    }
    idx
}

fn risk_rank(tier: &str) -> u8 {
    match tier.trim().to_ascii_lowercase().as_str() {
        "passive" => 0,
        "active_safe" => 1,
        "intrusive" => 2,
        "exploit_verify" => 3,
        _ => 1,
    }
}

/// 3-tier dynamic tool router:
/// Tier 1 = category index; Tier 2 = tokenized BM25-like + profile + risk filter;
/// Tier 3 = top `limit` (clamped 1..=20) schemas to keep LLM prompt overhead small.
pub fn route_tools(
    catalog: &[ToolManifest],
    query: &str,
    profile: Option<&str>,
    max_risk: Option<&str>,
    limit: usize,
) -> RouterResponse {
    let cat_idx = category_index(catalog);
    let cap = max_risk.map(risk_rank).unwrap_or(3);
    let lim = limit.clamp(1, 20);
    let prof = profile.map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty());
    let terms: Vec<String> = query
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-')
        .filter(|t| t.len() >= 2)
        .map(|s| s.to_string())
        .collect();

    let mut scored: Vec<RoutedTool> = Vec::new();
    for t in catalog {
        if risk_rank(&t.risk_tier) > cap {
            continue;
        }
        let mut score = 0.0f32;
        if let Some(ref p) = prof {
            if t.profiles.iter().any(|x| x.eq_ignore_ascii_case(p)) {
                score += 2.5;
            }
        }
        if terms.is_empty() {
            score += 1.0;
        } else {
            let id_l = t.id.to_ascii_lowercase();
            let name_l = t.name.to_ascii_lowercase();
            let cat_l = t.category.to_ascii_lowercase();
            let desc_l = t.description.to_ascii_lowercase();
            let tags_l = t.tags.join(" ").to_ascii_lowercase();
            let parser_l = t.parser.to_ascii_lowercase();

            for q in &terms {
                if id_l == *q || name_l == *q {
                    score += 6.0;
                } else if id_l.contains(q) || name_l.contains(q) {
                    score += 3.5;
                }
                if cat_l == *q {
                    score += 3.0;
                }
                if tags_l.contains(q) {
                    score += 2.5;
                }
                if parser_l == *q {
                    score += 1.5;
                }
                if desc_l.contains(q) {
                    score += 1.2;
                }
            }
        }

        if score > 0.0 && (terms.is_empty() || score >= 1.2 || prof.is_some()) {
            scored.push(RoutedTool {
                score,
                manifest: t.clone(),
            });
        }
    }

    scored.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.manifest.id.cmp(&b.manifest.id))
    });
    let matched_total = scored.len();
    scored.truncate(lim);

    RouterResponse {
        category_index: cat_idx,
        matched_total,
        tools: scored,
    }
}

fn fallback_catalog() -> Vec<ToolManifest> {
    vec![
        ToolManifest {
            id: "nuclei".into(), name: "Nuclei".into(), binary: "nuclei".into(),
            category: "web".into(), risk_tier: "active_safe".into(),
            profiles: vec!["fintech".into(), "web_app".into(), "api_first".into()],
            tags: vec!["cve".into(), "templates".into(), "http".into(), "jwt".into()],
            parser: "nuclei".into(), description: "Template-based vulnerability scanner".into(),
            example_args: "-u https://target.local -jsonl".into(),
        },
        ToolManifest {
            id: "gitleaks".into(), name: "Gitleaks".into(), binary: "gitleaks".into(),
            category: "secrets".into(), risk_tier: "passive".into(),
            profiles: vec!["fintech".into(), "web_app".into(), "cloud_k8s".into(), "blue_team".into()],
            tags: vec!["secrets".into(), "git".into(), "tokens".into(), "keys".into()],
            parser: "gitleaks".into(), description: "Git secret and credential leak scanner".into(),
            example_args: "detect --report-format json".into(),
        },
        ToolManifest {
            id: "semgrep".into(), name: "Semgrep".into(), binary: "semgrep".into(),
            category: "sast".into(), risk_tier: "passive".into(),
            profiles: vec!["fintech".into(), "web_app".into(), "api_first".into(), "blue_team".into()],
            tags: vec!["sast".into(), "code".into(), "owasp".into(), "injection".into()],
            parser: "semgrep".into(), description: "Static analysis code security scanner".into(),
            example_args: "scan --json".into(),
        },
        ToolManifest {
            id: "trivy".into(), name: "Trivy".into(), binary: "trivy".into(),
            category: "cloud".into(), risk_tier: "passive".into(),
            profiles: vec!["cloud_k8s".into(), "fintech".into(), "blue_team".into()],
            tags: vec!["container".into(), "iac".into(), "cve".into(), "k8s".into()],
            parser: "trivy".into(), description: "Container, IaC and dependency CVE scanner".into(),
            example_args: "fs --format json .".into(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn router_filters_by_risk_and_ranks_by_profile_and_tags() {
        let mut cat = fallback_catalog();
        cat.push(ToolManifest {
            id: "sqlmap".into(), name: "sqlmap".into(), binary: "sqlmap".into(),
            category: "api".into(), risk_tier: "exploit_verify".into(),
            profiles: vec!["web_app".into()],
            tags: vec!["sqli".into(), "secrets".into()],
            parser: "text".into(), description: "SQL injection verifier".into(),
            example_args: "".into(),
        });

        let res = route_tools(&cat, "secrets git", Some("fintech"), Some("passive"), 5);
        assert_eq!(res.tools[0].manifest.id, "gitleaks");
        assert!(res.tools.iter().all(|t| t.manifest.id != "sqlmap"));
        assert!(res.tools.iter().all(|t| t.manifest.risk_tier == "passive"));
    }

    #[test]
    fn validates_full_catalog_manifests_and_routing_precision() {
        let catalog_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("catalog");
        let cat = load_catalog(&catalog_dir);
        assert!(
            cat.len() >= 300,
            "expected >= 300 catalog manifests, got {}",
            cat.len()
        );

        let mut seen = std::collections::HashSet::new();
        for t in &cat {
            assert!(!t.id.trim().is_empty(), "empty tool id");
            assert!(seen.insert(t.id.clone()), "duplicate tool id: {}", t.id);
            assert!(!t.name.trim().is_empty(), "empty name for {}", t.id);
            assert!(!t.binary.trim().is_empty(), "empty binary for {}", t.id);
            assert!(!t.category.trim().is_empty(), "empty category for {}", t.id);
            assert!(
                matches!(
                    t.risk_tier.as_str(),
                    "passive" | "active_safe" | "intrusive" | "exploit_verify"
                ),
                "invalid risk_tier '{}' for {}",
                t.risk_tier,
                t.id
            );
            assert!(
                !t.description.trim().is_empty(),
                "empty description for {}",
                t.id
            );
        }

        // Precision spot-checks across 100+ tools
        let k8s = route_tools(&cat, "kubernetes terraform iac", Some("cloud_k8s"), Some("passive"), 8);
        assert!(k8s.tools.iter().take(5).any(|t| t.manifest.id == "tfsec" || t.manifest.id == "kubescape" || t.manifest.id == "checkov"));

        let mob = route_tools(&cat, "android apk mobile", None, Some("passive"), 6);
        assert!(mob.tools.iter().take(3).any(|t| t.manifest.id == "jadx" || t.manifest.id == "apktool"));

        let llm = route_tools(&cat, "llm prompt-injection jailbreak", None, Some("active_safe"), 5);
        assert!(llm.tools.iter().take(3).any(|t| t.manifest.id == "garak" || t.manifest.id == "promptfoo"));

        let blue = route_tools(&cat, "sigma yara dfir detection", Some("blue_team"), Some("passive"), 6);
        assert!(blue.tools.iter().take(3).any(|t| t.manifest.id == "yara" || t.manifest.id == "sigma-cli"));
    }
}
