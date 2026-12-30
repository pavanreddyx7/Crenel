use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::ExitCode;

use crenel_audit::AuditLog;
use crenel_core::{CrenelPaths, APP_VERSION};
use crenel_dlp::redact;
use crenel_scope::{RiskTier, ScopePolicy};
use crenel_sec::{integrity, parsers, router};

fn print_help() {
    println!(
        "crenel {APP_VERSION} — Headless CLI for Crenel Core & Crenel Security\n\n\
         USAGE:\n\
         \tcrenel version\n\
         \tcrenel scope check <target> [passive|active_safe|intrusive|exploit_verify]\n\
         \tcrenel router <query> [--profile <id>] [--max-risk <tier>] [--limit <n>]\n\
         \tcrenel parse <auto|sarif|nuclei|semgrep|gitleaks|trivy|nmap|ffuf> <file>\n\
         \tcrenel redact                 (reads stdin, writes DLP-redacted stdout)\n\
         \tcrenel audit verify           (verifies SHA-256 audit.log.jsonl chain)\n\
         \tcrenel verify-catalog         (verifies catalog/checksums.sha256 integrity)\n\
         \tcrenel sign-catalog           (regenerates catalog/checksums.sha256)"
    );
}

fn parse_tier(raw: &str) -> Option<RiskTier> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "passive" => Some(RiskTier::Passive),
        "active_safe" => Some(RiskTier::ActiveSafe),
        "intrusive" => Some(RiskTier::Intrusive),
        "exploit_verify" => Some(RiskTier::ExploitVerify),
        _ => None,
    }
}

fn resolve_catalog() -> PathBuf {
    if let Ok(p) = env::var("CRENEL_CATALOG_DIR") {
        return PathBuf::from(p);
    }
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cwd.join("catalog").is_dir() {
        return cwd.join("catalog");
    }
    PathBuf::from("/home/x7/Desktop/project/Crenel-latest/catalog")
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_help();
        return ExitCode::SUCCESS;
    }

    let paths = CrenelPaths::resolve();

    match args[0].as_str() {
        "version" | "--version" | "-V" => {
            println!("crenel {APP_VERSION}");
            ExitCode::SUCCESS
        }
        "scope" if args.get(1).map(|s| s.as_str()) == Some("check") => {
            let Some(target) = args.get(2) else {
                eprintln!("error: missing <target>");
                return ExitCode::from(1);
            };
            let tier = args.get(3).and_then(|t| parse_tier(t));
            let policy = ScopePolicy::load(&paths.config_dir.join("scope.json"));
            let dec = policy.check_target(target, tier);
            println!("{}", serde_json::to_string_pretty(&dec).unwrap_or_default());
            if dec.allowed {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(2)
            }
        }
        "router" => {
            let mut query_parts = Vec::new();
            let mut profile: Option<String> = None;
            let mut max_risk: Option<String> = None;
            let mut limit = 10usize;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--profile" => {
                        profile = args.get(i + 1).cloned();
                        i += 2;
                    }
                    "--max-risk" => {
                        max_risk = args.get(i + 1).cloned();
                        i += 2;
                    }
                    "--limit" => {
                        if let Some(n) = args.get(i + 1).and_then(|v| v.parse().ok()) {
                            limit = n;
                        }
                        i += 2;
                    }
                    other => {
                        query_parts.push(other.to_string());
                        i += 1;
                    }
                }
            }
            let catalog = router::load_catalog(&resolve_catalog());
            let res = router::route_tools(
                &catalog,
                &query_parts.join(" "),
                profile.as_deref(),
                max_risk.as_deref(),
                limit,
            );
            println!("{}", serde_json::to_string_pretty(&res).unwrap_or_default());
            ExitCode::SUCCESS
        }
        "parse" => {
            let (Some(fmt), Some(file)) = (args.get(1), args.get(2)) else {
                eprintln!("usage: crenel parse <format> <file>");
                return ExitCode::from(1);
            };
            let raw = match fs::read_to_string(file) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("error reading {file}: {e}");
                    return ExitCode::from(1);
                }
            };
            match parsers::parse_auto(fmt, &raw) {
                Ok((detected, items)) => {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "format": detected,
                            "count": items.len(),
                            "findings": items
                        }))
                        .unwrap_or_default()
                    );
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("parse error: {e}");
                    ExitCode::from(1)
                }
            }
        }
        "redact" => {
            let mut buf = String::new();
            if let Err(e) = io::stdin().read_to_string(&mut buf) {
                eprintln!("stdin error: {e}");
                return ExitCode::from(1);
            }
            let report = redact(&buf);
            print!("{}", report.redacted_text);
            ExitCode::SUCCESS
        }
        "audit" if args.get(1).map(|s| s.as_str()) == Some("verify") => {
            let audit = AuditLog::open(&paths.data_dir);
            let res = audit.verify_chain();
            println!("{}", serde_json::to_string_pretty(&res).unwrap_or_default());
            if res.valid {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "verify-catalog" => {
            let report = integrity::verify_manifest(&resolve_catalog());
            println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
            if report.valid {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "sign-catalog" => {
            match integrity::write_manifest(&resolve_catalog()) {
                Ok(n) => {
                    println!("wrote catalog/checksums.sha256 ({n} files)");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::from(1)
                }
            }
        }
        other => {
            eprintln!("unknown command: {other}\n");
            print_help();
            ExitCode::from(1)
        }
    }
}
