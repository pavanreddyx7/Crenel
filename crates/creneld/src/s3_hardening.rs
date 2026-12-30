use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Request, State};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use crenel_sec::integrity::verify_manifest;

use crate::s2_hub::resolve_catalog_dir;
use crate::DaemonState;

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

/// Optional strict CSRF middleware enabled via `CRENEL_REQUIRE_CSRF=1`.
/// Verifies `x-crenel-csrf-token` on all mutating HTTP requests while allowing
/// loopback dev mode cleanly when unset.
pub async fn csrf_middleware(
    State(state): State<Arc<DaemonState>>,
    req: Request,
    next: Next,
) -> Response {
    let required = std::env::var("CRENEL_REQUIRE_CSRF")
        .map(|v| v == "1")
        .unwrap_or(false);
    if !required {
        return next.run(req).await;
    }
    let method = req.method();
    if method == Method::GET || method == Method::HEAD || method == Method::OPTIONS {
        return next.run(req).await;
    }
    let path = req.uri().path();
    if path == "/api/health" || path == "/api/s3/csrf" {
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
    let csrf_required = std::env::var("CRENEL_REQUIRE_CSRF")
        .map(|v| v == "1")
        .unwrap_or(false);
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
}
