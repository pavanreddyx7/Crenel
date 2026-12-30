use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use crenel_scope::RiskTier;
use serde::Deserialize;

use crate::DaemonState;

const DEFAULT_CDP_PORT: u16 = 9222;

fn cdp_base() -> String {
    std::env::var("CRENEL_CDP_URL").unwrap_or_else(|_| format!("http://127.0.0.1:{DEFAULT_CDP_PORT}"))
}

fn find_chromium() -> Option<&'static str> {
    for bin in ["chromium", "google-chrome", "chromium-browser"] {
        if Command::new("which")
            .arg(bin)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return Some(bin);
        }
    }
    None
}

pub async fn fetch_cdp_tabs(state: &DaemonState) -> Result<Vec<serde_json::Value>, String> {
    let url = format!("{}/json/list", cdp_base().trim_end_matches('/'));
    let resp = state
        .http
        .get(&url)
        .timeout(Duration::from_millis(900))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("CDP HTTP {}", resp.status()));
    }
    resp.json::<Vec<serde_json::Value>>()
        .await
        .map_err(|e| e.to_string())
}

pub async fn navigate_cdp_tab(state: &DaemonState, target_url: &str) -> Result<serde_json::Value, String> {
    let base = cdp_base();
    let encoded = url_encode(target_url);
    let url = format!("{}/json/new?{encoded}", base.trim_end_matches('/'));
    let resp = state
        .http
        .put(&url)
        .timeout(Duration::from_secs(4))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("CDP HTTP {}", resp.status()));
    }
    resp.json::<serde_json::Value>()
        .await
        .map_err(|e| e.to_string())
}

fn url_encode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn routes() -> Router<Arc<DaemonState>> {
    Router::new()
        .route("/api/s3/browser/status", get(handle_status))
        .route("/api/s3/browser/tabs", get(handle_tabs))
        .route("/api/s3/browser/launch", post(handle_launch))
        .route("/api/s3/browser/navigate", post(handle_navigate))
}

async fn handle_status(State(state): State<Arc<DaemonState>>) -> Json<serde_json::Value> {
    let tabs = fetch_cdp_tabs(&state).await;
    match tabs {
        Ok(list) => Json(serde_json::json!({
            "cdp_online": true,
            "cdp_url": cdp_base(),
            "chromium_available": find_chromium().is_some(),
            "tab_count": list.len()
        })),
        Err(err) => Json(serde_json::json!({
            "cdp_online": false,
            "cdp_url": cdp_base(),
            "chromium_available": find_chromium().is_some(),
            "error": err
        })),
    }
}

async fn handle_tabs(
    State(state): State<Arc<DaemonState>>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    match fetch_cdp_tabs(&state).await {
        Ok(list) => Ok(Json(serde_json::json!({ "tabs": list }))),
        Err(e) => Err((
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({ "error": format!("CDP unreachable: {e}") })),
        )),
    }
}

#[derive(Debug, Deserialize)]
struct LaunchReq {
    #[serde(default = "default_start_url")]
    url: String,
    #[serde(default = "default_proxy")]
    proxy_addr: String,
}

fn default_start_url() -> String {
    "http://127.0.0.1:1420".into()
}

fn default_proxy() -> String {
    std::env::var("CRENEL_PROXY_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into())
}

async fn handle_launch(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<LaunchReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let target = req.url.trim();
    if !target.starts_with("http://") && !target.starts_with("https://") {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "URL must start with http:// or https://" })),
        ));
    }
    let scope = state.scope.lock().expect("scope lock").clone();
    let dec = scope.check_target(target, Some(RiskTier::Passive));
    if !dec.allowed {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": format!("scope gate blocked: {}", dec.reason) })),
        ));
    }
    let Some(bin) = find_chromium() else {
        return Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "chromium / google-chrome not found on PATH" })),
        ));
    };

    let profile_dir = state.paths.runtime_dir.join("chromium-cdp");
    let _ = std::fs::create_dir_all(&profile_dir);
    let proxy_arg = format!("--proxy-server=http://{}", req.proxy_addr.trim());
    let data_arg = format!("--user-data-dir={}", profile_dir.display());
    let cdp_arg = format!("--remote-debugging-port={DEFAULT_CDP_PORT}");

    Command::new(bin)
        .args([
            cdp_arg.as_str(),
            "--remote-debugging-address=127.0.0.1",
            proxy_arg.as_str(),
            data_arg.as_str(),
            "--no-first-run",
            "--no-default-browser-check",
            target,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("failed to spawn {bin}: {e}") })),
            )
        })?;

    let _ = state.audit.append(
        "user",
        "cdp_browser_launched",
        &serde_json::json!({ "url": target, "proxy": req.proxy_addr, "cdp_port": DEFAULT_CDP_PORT }),
    );
    Ok(Json(serde_json::json!({
        "ok": true,
        "binary": bin,
        "cdp_url": cdp_base(),
        "proxy_addr": req.proxy_addr,
        "url": target
    })))
}

#[derive(Debug, Deserialize)]
struct NavReq {
    url: String,
}

async fn handle_navigate(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<NavReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let target = req.url.trim();
    if !target.starts_with("http://") && !target.starts_with("https://") {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "URL must start with http:// or https://" })),
        ));
    }
    let scope = state.scope.lock().expect("scope lock").clone();
    let dec = scope.check_target(target, Some(RiskTier::ActiveSafe));
    if !dec.allowed {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": format!("scope gate blocked: {}", dec.reason) })),
        ));
    }
    match navigate_cdp_tab(&state, target).await {
        Ok(tab) => {
            let _ = state.audit.append(
                "user",
                "cdp_browser_navigated",
                &serde_json::json!({ "url": target }),
            );
            Ok(Json(serde_json::json!({ "ok": true, "tab": tab })))
        }
        Err(e) => Err((
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({ "error": format!("CDP navigate failed: {e}") })),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_cdp_urls_cleanly() {
        assert_eq!(url_encode("http://127.0.0.1:8080/a?b=1"), "http%3A%2F%2F127.0.0.1%3A8080%2Fa%3Fb%3D1");
    }
}
