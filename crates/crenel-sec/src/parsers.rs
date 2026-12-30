use crenel_storage::NewFindingInput;
use serde_json::Value;

fn norm_sev(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "critical" | "crit" => "critical".into(),
        "high" | "error" => "high".into(),
        "medium" | "moderate" | "warning" | "warn" => "medium".into(),
        "low" => "low".into(),
        _ => "info".into(),
    }
}

fn default_cvss(sev: &str) -> f64 {
    match sev {
        "critical" => 9.3,
        "high" => 7.8,
        "medium" => 5.3,
        "low" => 3.1,
        _ => 0.0,
    }
}

pub fn parse_auto(format: &str, payload: &str) -> Result<(String, Vec<NewFindingInput>), String> {
    let fmt = format.trim().to_ascii_lowercase();
    match fmt.as_str() {
        "sarif" => Ok(("sarif".into(), parse_sarif(payload)?)),
        "nuclei" => Ok(("nuclei".into(), parse_nuclei_jsonl(payload)?)),
        "semgrep" => Ok(("semgrep".into(), parse_semgrep_json(payload)?)),
        "gitleaks" => Ok(("gitleaks".into(), parse_gitleaks_json(payload)?)),
        "trivy" => Ok(("trivy".into(), parse_trivy_json(payload)?)),
        "auto" | "" => {
            let trimmed = payload.trim();
            if trimmed.is_empty() {
                return Err("empty payload".into());
            }
            if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                if val.get("runs").is_some()
                    && val
                        .get("version")
                        .and_then(|v| v.as_str())
                        .map(|v| v.starts_with("2.1"))
                        .unwrap_or(false)
                {
                    return Ok(("sarif".into(), parse_sarif_val(&val)));
                }
                if val.get("Results").and_then(|v| v.as_array()).is_some() {
                    return Ok(("trivy".into(), parse_trivy_val(&val)));
                }
                if val.get("results").and_then(|v| v.as_array()).is_some() {
                    return Ok(("semgrep".into(), parse_semgrep_val(&val)));
                }
                if val
                    .as_array()
                    .and_then(|a| a.first())
                    .map(|o| o.get("RuleID").is_some() || o.get("Secret").is_some())
                    .unwrap_or(false)
                {
                    return Ok(("gitleaks".into(), parse_gitleaks_val(&val)));
                }
                if val.get("template-id").is_some() || val.get("matched-at").is_some() {
                    return Ok(("nuclei".into(), parse_nuclei_jsonl(trimmed)?));
                }
                Err("unrecognized JSON scanner format (supported: sarif, nuclei, semgrep, gitleaks, trivy)".into())
            } else {
                // Fall back to Nuclei JSONL line-by-line parse
                let items = parse_nuclei_jsonl(trimmed)?;
                if items.is_empty() {
                    Err("could not detect format or parse any findings".into())
                } else {
                    Ok(("nuclei".into(), items))
                }
            }
        }
        other => Err(format!("unsupported format: {other}")),
    }
}

pub fn parse_sarif(payload: &str) -> Result<Vec<NewFindingInput>, String> {
    let val: Value = serde_json::from_str(payload).map_err(|e| format!("invalid SARIF JSON: {e}"))?;
    Ok(parse_sarif_val(&val))
}

fn parse_sarif_val(val: &Value) -> Vec<NewFindingInput> {
    let mut out = Vec::new();
    let Some(runs) = val.get("runs").and_then(|v| v.as_array()) else {
        return out;
    };
    for run in runs {
        let driver = run
            .get("tool")
            .and_then(|t| t.get("driver"))
            .and_then(|d| d.get("name"))
            .and_then(|s| s.as_str())
            .unwrap_or("sarif");
        let Some(results) = run.get("results").and_then(|v| v.as_array()) else {
            continue;
        };
        for r in results {
            let rule_id = r.get("ruleId").and_then(|v| v.as_str()).unwrap_or("finding");
            let msg = r
                .get("message")
                .and_then(|m| m.get("text"))
                .and_then(|t| t.as_str())
                .unwrap_or(rule_id);
            let level = r.get("level").and_then(|v| v.as_str()).unwrap_or("warning");
            let sev = norm_sev(level);
            let uri = r
                .get("locations")
                .and_then(|l| l.as_array())
                .and_then(|a| a.first())
                .and_then(|f| f.get("physicalLocation"))
                .and_then(|p| p.get("artifactLocation"))
                .and_then(|a| a.get("uri"))
                .and_then(|u| u.as_str())
                .unwrap_or("");
            out.push(NewFindingInput {
                title: msg.chars().take(160).collect(),
                severity: sev.clone(),
                cvss: default_cvss(&sev),
                cwe: if rule_id.to_ascii_uppercase().starts_with("CWE-") {
                    rule_id.to_string()
                } else {
                    String::new()
                },
                owasp: String::new(),
                asset: driver.to_string(),
                endpoint: uri.to_string(),
                tool_source: driver.to_ascii_lowercase(),
                evidence: format!("rule={rule_id} location={uri}"),
                remediation: "Review rule finding and apply recommended patch.".into(),
            });
        }
    }
    out
}

pub fn parse_nuclei_jsonl(payload: &str) -> Result<Vec<NewFindingInput>, String> {
    let mut out = Vec::new();
    for line in payload.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(t) else {
            continue;
        };
        let tid = v.get("template-id").and_then(|x| x.as_str()).unwrap_or("nuclei");
        let info = v.get("info");
        let name = info
            .and_then(|i| i.get("name"))
            .and_then(|x| x.as_str())
            .unwrap_or(tid);
        let sev = norm_sev(
            info.and_then(|i| i.get("severity"))
                .and_then(|x| x.as_str())
                .unwrap_or("info"),
        );
        let matched = v
            .get("matched-at")
            .or_else(|| v.get("host"))
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let host = v.get("host").and_then(|x| x.as_str()).unwrap_or(matched);
        let cwe = info
            .and_then(|i| i.get("classification"))
            .and_then(|c| c.get("cwe-id"))
            .and_then(|arr| arr.as_array())
            .and_then(|a| a.first())
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let desc = info
            .and_then(|i| i.get("description"))
            .and_then(|x| x.as_str())
            .unwrap_or("");
        out.push(NewFindingInput {
            title: name.to_string(),
            severity: sev.clone(),
            cvss: default_cvss(&sev),
            cwe: cwe.to_string(),
            owasp: String::new(),
            asset: host.to_string(),
            endpoint: matched.to_string(),
            tool_source: "nuclei".into(),
            evidence: format!("template={tid} matched={matched} {desc}"),
            remediation: "Validate Nuclei template finding and remediate root cause.".into(),
        });
    }
    Ok(out)
}

pub fn parse_semgrep_json(payload: &str) -> Result<Vec<NewFindingInput>, String> {
    let val: Value = serde_json::from_str(payload).map_err(|e| format!("invalid Semgrep JSON: {e}"))?;
    Ok(parse_semgrep_val(&val))
}

fn parse_semgrep_val(val: &Value) -> Vec<NewFindingInput> {
    let mut out = Vec::new();
    let Some(results) = val.get("results").and_then(|v| v.as_array()) else {
        return out;
    };
    for r in results {
        let check_id = r.get("check_id").and_then(|v| v.as_str()).unwrap_or("semgrep-rule");
        let path = r.get("path").and_then(|v| v.as_str()).unwrap_or("");
        let line = r
            .get("start")
            .and_then(|s| s.get("line"))
            .and_then(|l| l.as_u64())
            .unwrap_or(0);
        let extra = r.get("extra");
        let sev = norm_sev(
            extra
                .and_then(|e| e.get("severity"))
                .and_then(|s| s.as_str())
                .unwrap_or("warning"),
        );
        let message = extra
            .and_then(|e| e.get("message"))
            .and_then(|s| s.as_str())
            .unwrap_or(check_id);
        let cwe = extra
            .and_then(|e| e.get("metadata"))
            .and_then(|m| m.get("cwe"))
            .and_then(|c| {
                c.as_str()
                    .map(|s| s.to_string())
                    .or_else(|| c.as_array().and_then(|a| a.first()).and_then(|x| x.as_str()).map(|s| s.to_string()))
            })
            .unwrap_or_default();
        out.push(NewFindingInput {
            title: message.chars().take(160).collect(),
            severity: sev.clone(),
            cvss: default_cvss(&sev),
            cwe,
            owasp: String::new(),
            asset: path.to_string(),
            endpoint: if line > 0 { format!("L{line}") } else { String::new() },
            tool_source: "semgrep".into(),
            evidence: format!("rule={check_id} file={path}:{line}"),
            remediation: "Review flagged code path and apply secure pattern.".into(),
        });
    }
    out
}

pub fn parse_gitleaks_json(payload: &str) -> Result<Vec<NewFindingInput>, String> {
    let val: Value = serde_json::from_str(payload).map_err(|e| format!("invalid Gitleaks JSON: {e}"))?;
    Ok(parse_gitleaks_val(&val))
}

fn parse_gitleaks_val(val: &Value) -> Vec<NewFindingInput> {
    let mut out = Vec::new();
    let Some(arr) = val.as_array() else {
        return out;
    };
    for r in arr {
        let rule = r.get("RuleID").and_then(|v| v.as_str()).unwrap_or("secret-leak");
        let file = r.get("File").and_then(|v| v.as_str()).unwrap_or("");
        let line = r.get("StartLine").and_then(|v| v.as_u64()).unwrap_or(0);
        let desc = r.get("Description").and_then(|v| v.as_str()).unwrap_or(rule);
        // Never persist the raw Secret field in SQLite!
        out.push(NewFindingInput {
            title: format!("Hardcoded Secret: {desc}"),
            severity: "high".into(),
            cvss: 8.2,
            cwe: "CWE-798".into(),
            owasp: "A02:2021".into(),
            asset: file.to_string(),
            endpoint: format!("L{line}"),
            tool_source: "gitleaks".into(),
            evidence: format!("rule={rule} file={file}:{line} secret=[REDACTED:GITLEAKS]"),
            remediation: "Revoke/rotate credential immediately and move to vault/secret manager.".into(),
        });
    }
    out
}

pub fn parse_trivy_json(payload: &str) -> Result<Vec<NewFindingInput>, String> {
    let val: Value = serde_json::from_str(payload).map_err(|e| format!("invalid Trivy JSON: {e}"))?;
    Ok(parse_trivy_val(&val))
}

fn parse_trivy_val(val: &Value) -> Vec<NewFindingInput> {
    let mut out = Vec::new();
    let Some(results) = val.get("Results").and_then(|v| v.as_array()) else {
        return out;
    };
    for res in results {
        let target = res.get("Target").and_then(|v| v.as_str()).unwrap_or("image");
        let Some(vulns) = res.get("Vulnerabilities").and_then(|v| v.as_array()) else {
            continue;
        };
        for vuln in vulns {
            let vid = vuln.get("VulnerabilityID").and_then(|v| v.as_str()).unwrap_or("CVE");
            let pkg = vuln.get("PkgName").and_then(|v| v.as_str()).unwrap_or("pkg");
            let sev = norm_sev(vuln.get("Severity").and_then(|v| v.as_str()).unwrap_or("medium"));
            let title = vuln.get("Title").and_then(|v| v.as_str()).unwrap_or(vid);
            let fixed = vuln.get("FixedVersion").and_then(|v| v.as_str()).unwrap_or("");
            out.push(NewFindingInput {
                title: format!("{vid} in {pkg}: {title}").chars().take(160).collect(),
                severity: sev.clone(),
                cvss: default_cvss(&sev),
                cwe: String::new(),
                owasp: "A06:2021".into(),
                asset: target.to_string(),
                endpoint: pkg.to_string(),
                tool_source: "trivy".into(),
                evidence: format!("cve={vid} pkg={pkg} fixed={fixed}"),
                remediation: if fixed.is_empty() {
                    "Monitor upstream advisory and apply compensating controls.".into()
                } else {
                    format!("Upgrade {pkg} to version {fixed} or later.")
                },
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sarif_nuclei_gitleaks_and_redacts_secrets() {
        let sarif = r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Trivy"}},"results":[{"ruleId":"CWE-79","level":"error","message":{"text":"XSS vuln"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"app.js"}}}]}]}]}"#;
        let (fmt, items) = parse_auto("auto", sarif).unwrap();
        assert_eq!(fmt, "sarif");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].severity, "high");

        let nuclei = r#"{"template-id":"cors-misconfig","host":"https://api.local","matched-at":"https://api.local/v1","info":{"name":"CORS Misconfiguration","severity":"medium","classification":{"cwe-id":["CWE-942"]}}}"#;
        let (fmt, items) = parse_auto("auto", nuclei).unwrap();
        assert_eq!(fmt, "nuclei");
        assert_eq!(items[0].cwe, "CWE-942");

        let gl = r#"[{"RuleID":"aws-key","File":".env","StartLine":4,"Description":"AWS Key","Secret":"AKIASECRETVALUE12345"}]"#;
        let (fmt, items) = parse_auto("auto", gl).unwrap();
        assert_eq!(fmt, "gitleaks");
        assert!(!items[0].evidence.contains("AKIASECRETVALUE12345"));
        assert!(items[0].evidence.contains("[REDACTED:GITLEAKS]"));
    }
}
