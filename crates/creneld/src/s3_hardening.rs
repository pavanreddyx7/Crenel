use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Request, State};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use crenel_sec::integrity::verify_manifest;
use crenel_vault::SecretVault;
use zeroize::Zeroizing;

use crate::s2_hub::resolve_catalog_dir;
use crate::DaemonState;

#[allow(dead_code)] // Consumed by S4-P1d / container runner seam during PR #4 integration
const BLOCKED_INJECT_VARS: &[&str] = &[
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "LD_AUDIT",
    "PATH",
    "HOME",
    "SHELL",
    "IFS",
    "BASH_ENV",
    "ENV",
    "PYTHONPATH",
    "NODE_OPTIONS",
    "CRENEL_REQUIRE_CSRF",
];

/// Constant-time comparison preventing timing side-channels on CSRF token verification.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Stage 4 default-on CSRF enforcement: enabled unless explicitly disabled via
/// `CRENEL_REQUIRE_CSRF=0` or `CRENEL_REQUIRE_CSRF=false`.
pub fn csrf_is_required() -> bool {
    match std::env::var("CRENEL_REQUIRE_CSRF") {
        Ok(v) => !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false" | "off"),
        Err(_) => true,
    }
}

/// S4-P1d: Resolves scoped credentials from `SecretVault` into an in-memory
/// runtime environment map for isolated tool execution. Values stay wrapped in
/// `Zeroizing<String>` so they are wiped on drop and never logged, saved into
/// transcripts, or sent to cloud LLMs.
#[allow(dead_code)] // S4-P1d seam consumed by container runner during PR #4 integration
pub fn resolve_runtime_secrets(
    vault: &SecretVault,
    mappings: &[(String, String)],
) -> HashMap<String, Zeroizing<String>> {
    let mut out = HashMap::new();
    for (env_name, vault_key) in mappings {
        let name = env_name.trim();
        let key = vault_key.trim();
        if name.is_empty() || key.is_empty() {
            continue;
        }
        let valid_name = name.bytes().next().is_some_and(|b| b.is_ascii_uppercase() || b == b'_')
            && name
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
        if !valid_name || BLOCKED_INJECT_VARS.contains(&name) {
            continue;
        }
        if !key.starts_with("cred:") && !key.starts_with("env:") {
            continue;
        }
        if let Ok(Some(secret)) = vault.get(key) {
            out.insert(name.to_string(), secret);
        }
    }
    out
}

/// Strict CSRF middleware enabled by default in Stage 4.
/// Verifies `x-crenel-csrf-token` on all mutating HTTP requests.
pub async fn csrf_middleware(
    State(state): State<Arc<DaemonState>>,
    req: Request,
    next: Next,
) -> Response {
    if !csrf_is_required() {
        return next.run(req).await;
    }
    let method = req.method();
    if method == Method::GET || method == Method::HEAD || method == Method::OPTIONS {
        return next.run(req).await;
    }
    let path = req.uri().path();
    if path == "/api/health" {
        return next.run(req).await;
    }
    let provided = req
        .headers()
        .get("x-crenel-csrf-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !constant_time_eq(provided.as_bytes(), state.csrf_token.as_bytes()) {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": "missing or invalid x-crenel-csrf-token header"
            })),
        )
            .into_response();
    }
    next.run(req).await
}

pub fn routes() -> Router<Arc<DaemonState>> {
    Router::new()
        .route("/api/s3/integrity", get(handle_integrity))
        .route("/api/s3/posture", get(handle_posture))
}

async fn handle_integrity() -> Json<serde_json::Value> {
    let report = verify_manifest(&resolve_catalog_dir());
    Json(serde_json::to_value(report).unwrap_or_default())
}

async fn handle_posture(State(state): State<Arc<DaemonState>>) -> Json<serde_json::Value> {
    let csrf_required = csrf_is_required();
    let integrity = verify_manifest(&resolve_catalog_dir());
    let audit = state.audit.verify_chain();
    let runtimes = state
        .http
        .get(format!("{}/api/runtimes", state.fabric_url.trim_end_matches('/')))
        .timeout(Duration::from_millis(600))
        .send()
        .await
        .ok()
        .and_then(|r| if r.status().is_success() { Some(r) } else { None });
    let runtime_json = match runtimes {
        Some(r) => r.json::<serde_json::Value>().await.unwrap_or_default(),
        None => serde_json::json!({ "online": false }),
    };

    Json(serde_json::json!({
        "loopback_only": true,
        "csrf_header": "x-crenel-csrf-token",
        "csrf_required": csrf_required,
        "active_engagement": state.storage.active_engagement_id(),
        "engagement_isolation": state.storage.active_engagement_dir().is_some(),
        "catalog_integrity_valid": integrity.valid,
        "catalog_verified_files": integrity.verified,
        "catalog_total_files": integrity.total_files,
        "audit_chain_valid": audit.valid,
        "audit_entries": audit.total_entries,
        "isolation_runtimes": runtime_json,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_eq_works() {
        assert!(constant_time_eq(b"secret-123", b"secret-123"));
        assert!(!constant_time_eq(b"secret-123", b"secret-124"));
        assert!(!constant_time_eq(b"short", b"longer"));
    }

    #[test]
    fn runtime_secret_injection_blocks_dangerous_vars() {
        let tmp = std::env::temp_dir().join(format!("crenel-inj-test-{}", rand::random::<u64>()));
        let vault = SecretVault::open(&tmp).unwrap();
        vault.set("cred:api_tok", "super-secret-value").unwrap();
        vault.set("provider:openai", "must-not-inject").unwrap();

        let resolved = resolve_runtime_secrets(
            &vault,
            &[
                ("TARGET_API_TOKEN".into(), "cred:api_tok".into()),
                ("LD_PRELOAD".into(), "cred:api_tok".into()),
                ("PATH".into(), "cred:api_tok".into()),
                ("OPENAI_KEY".into(), "provider:openai".into()),
                ("bad-name".into(), "cred:api_tok".into()),
            ],
        );

        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved.get("TARGET_API_TOKEN").unwrap().as_str(), "super-secret-value");
        assert!(!resolved.contains_key("LD_PRELOAD"));
        assert!(!resolved.contains_key("PATH"));
        assert!(!resolved.contains_key("OPENAI_KEY"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
