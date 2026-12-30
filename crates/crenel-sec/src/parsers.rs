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
        "nmap" | "nmap_xml" => Ok(("nmap".into(), parse_nmap_xml(payload)?)),
        "ffuf" => Ok(("ffuf".into(), parse_ffuf_json(payload)?)),
        "auto" | "" => {
            let trimmed = payload.trim();
            if trimmed.is_empty() {
                return Err("empty payload".into());
            }
            if trimmed.starts_with('<') && trimmed.contains("<nmaprun") {
                return Ok(("nmap".into(), parse_nmap_xml(trimmed)?));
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
                    // Distinguish ffuf (`commandline` or result `position`/`status`) vs Semgrep
                    let is_ffuf = val.get("commandline").is_some()
                        || val
                            .get("results")
                            .and_then(|v| v.as_array())
                            .and_then(|a| a.first())
                            .map(|o| o.get("status").is_some() && o.get("url").is_some())
                            .unwrap_or(false);
                    if is_ffuf {
                        return Ok(("ffuf".into(), parse_ffuf_val(&val)));
                    }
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

    #[test]
    fn parses_nmap_xml_and_ffuf_json() {
        let nmap = r#"<?xml version="1.0"?><nmaprun><host><address addr="10.0.0.5" addrtype="ipv4"/><ports><port protocol="tcp" portid="443"><state state="open"/><service name="https" product="nginx" version="1.26"/></port><port protocol="tcp" portid="22"><state state="closed"/><service name="ssh"/></port></ports></host></nmaprun>"#;
        let (fmt, items) = parse_auto("auto", nmap).unwrap();
        assert_eq!(fmt, "nmap");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].asset, "10.0.0.5");
        assert!(items[0].title.contains("443/tcp"));

        let ffuf = r#"{"commandline":"ffuf -u http://127.0.0.1/FUZZ","results":[{"input":{"FUZZ":"admin"},"status":200,"length":1024,"words":55,"url":"http://127.0.0.1/admin"}]}"#;
        let (fmt, items) = parse_auto("auto", ffuf).unwrap();
        assert_eq!(fmt, "ffuf");
        assert_eq!(items.len(), 1);
        assert!(items[0].title.contains("admin"));
    }
}

fn xml_attr<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("{key}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')?;
    Some(&tag[start..start + end])
}

pub fn parse_nmap_xml(payload: &str) -> Result<Vec<NewFindingInput>, String> {
    if !payload.contains("<nmaprun") {
        return Err("invalid Nmap XML (missing <nmaprun>)".into());
    }
    let mut out = Vec::new();
    for host_chunk in payload.split("<host").skip(1) {
        let host_end = host_chunk.find("</host>").unwrap_or(host_chunk.len());
        let host_body = &host_chunk[..host_end];
        let addr = host_body
            .split("<address")
            .skip(1)
            .filter_map(|t| {
                let end = t.find('>').unwrap_or(t.len());
                xml_attr(&t[..end], "addr")
            })
            .next()
            .unwrap_or("unknown");

        for port_chunk in host_body.split("<port ").skip(1) {
            let p_end = port_chunk.find("</port>").unwrap_or(port_chunk.len());
            let pb = &port_chunk[..p_end];
            if !pb.contains("state=\"open\"") {
                continue;
            }
            let header_end = pb.find('>').unwrap_or(pb.len());
            let port_id = xml_attr(&pb[..header_end], "portid").unwrap_or("0");
            let proto = xml_attr(&pb[..header_end], "protocol").unwrap_or("tcp");
            let (svc_name, product, version) = pb
                .split("<service")
                .nth(1)
                .map(|s| {
                    let se = s.find('>').unwrap_or(s.len());
                    let tag = &s[..se];
                    (
                        xml_attr(tag, "name").unwrap_or("unknown"),
                        xml_attr(tag, "product").unwrap_or(""),
                        xml_attr(tag, "version").unwrap_or(""),
                    )
                })
                .unwrap_or(("unknown", "", ""));
            let detail = format!("{svc_name} {product} {version}").trim().to_string();
            out.push(NewFindingInput {
                title: format!("Open Service {port_id}/{proto} ({svc_name})"),
                severity: "info".into(),
                cvss: 0.0,
                cwe: String::new(),
                owasp: String::new(),
                asset: addr.to_string(),
                endpoint: format!("{proto}://{addr}:{port_id}"),
                tool_source: "nmap".into(),
                evidence: format!("host={addr} port={port_id}/{proto} service={detail}"),
                remediation: "Verify service is intentionally exposed and patched to a supported version.".into(),
            });
        }
    }
    Ok(out)
}

pub fn parse_ffuf_json(payload: &str) -> Result<Vec<NewFindingInput>, String> {
    let val: Value = serde_json::from_str(payload).map_err(|e| format!("invalid ffuf JSON: {e}"))?;
    Ok(parse_ffuf_val(&val))
}

fn parse_ffuf_val(val: &Value) -> Vec<NewFindingInput> {
    let mut out = Vec::new();
    let Some(results) = val.get("results").and_then(|v| v.as_array()) else {
        return out;
    };
    for r in results {
        let url = r.get("url").and_then(|v| v.as_str()).unwrap_or("");
        let status = r.get("status").and_then(|v| v.as_u64()).unwrap_or(0);
        let len = r.get("length").and_then(|v| v.as_u64()).unwrap_or(0);
        let fuzz = r
            .get("input")
            .and_then(|i| i.get("FUZZ"))
            .and_then(|v| v.as_str())
            .unwrap_or("path");
        let sev = if status == 200 && ["admin", "backup", ".env", ".git", "debug", "swagger"].iter().any(|k| url.to_ascii_lowercase().contains(k)) {
            "medium"
        } else {
            "info"
        };
        out.push(NewFindingInput {
            title: format!("Discovered Endpoint: {fuzz} (HTTP {status})"),
            severity: sev.into(),
            cvss: default_cvss(sev),
            cwe: if sev == "medium" { "CWE-200".into() } else { String::new() },
            owasp: String::new(),
            asset: url.split('/').nth(2).unwrap_or(url).to_string(),
            endpoint: url.to_string(),
            tool_source: "ffuf".into(),
            evidence: format!("url={url} status={status} length={len}"),
            remediation: "Confirm discovered endpoint requires proper authentication and exposes no sensitive files.".into(),
        });
    }
    out
}
