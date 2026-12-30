use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use crenel_dlp::redact;
use crenel_scope::{RiskTier, ScopePolicy};
use serde::Deserialize;

use crate::DaemonState;

pub fn routes() -> Router<Arc<DaemonState>> {
    Router::new()
        .route("/api/s2/status", get(handle_status))
        .route("/api/s2/scope", get(handle_get_scope).put(handle_put_scope))
        .route("/api/s2/scope/check", post(handle_check_scope))
        .route("/api/s2/proxy/config", post(handle_proxy_config))
        .route(
            "/api/s2/proxy/history",
            get(handle_proxy_history).delete(handle_clear_history),
        )
        .route("/api/s2/proxy/ca.crt", get(handle_ca_cert))
        .route("/api/s2/proxy/ask-agent", post(handle_ask_agent))
        .route("/api/s2/intercept", get(handle_list_intercepts))
        .route("/api/s2/intercept/{id}/decide", post(handle_decide_intercept))
        .route("/api/s2/intercept/forward-all", post(handle_forward_all))
        .route("/api/s2/repeater/send", post(handle_repeater_send))
        .route("/api/s2/tools", get(handle_list_tools))
        .route("/api/s2/jobs", get(handle_list_jobs).post(handle_start_job))
        .route("/api/s2/jobs/{id}", get(handle_get_job))
        .route("/api/s2/jobs/{id}/cancel", post(handle_cancel_job))
        .route("/api/s2/jobs/{id}/ingest", post(handle_ingest_job))
        .route("/api/s2/browser/launch", post(handle_launch_proxied_browser))
}

fn fabric_err<E: std::fmt::Display>(e: E) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::BAD_GATEWAY,
        Json(serde_json::json!({
            "error": format!("crenel-fabric-go unreachable: {e}"),
            "hint": "Start Stage 2 fabric with ./scripts/dev.sh or go run ./services/tool-fabric-go"
        })),
    )
}

async fn forward_json(
    state: &DaemonState,
    method: reqwest::Method,
    path: &str,
    body: Option<serde_json::Value>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    let url = format!("{}{}", state.fabric_url.trim_end_matches('/'), path);
    let mut req = state.http.request(method, &url).timeout(Duration::from_secs(20));
    if let Some(b) = body {
        req = req.json(&b);
    }
    let resp = req.send().await.map_err(fabric_err)?;
    let status = StatusCode::from_u16(resp.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let val = resp
        .json::<serde_json::Value>()
        .await
        .unwrap_or_else(|_| serde_json::json!({}));
    Ok((status, Json(val)))
}

async fn handle_status(State(state): State<Arc<DaemonState>>) -> Json<serde_json::Value> {
    let url = format!("{}/health", state.fabric_url.trim_end_matches('/'));
    match state.http.get(&url).timeout(Duration::from_millis(900)).send().await {
        Ok(resp) if resp.status().is_success() => {
            let mut val = resp
                .json::<serde_json::Value>()
                .await
                .unwrap_or_else(|_| serde_json::json!({}));
            if let Some(obj) = val.as_object_mut() {
                obj.insert("online".into(), serde_json::Value::Bool(true));
                obj.insert("fabric_url".into(), serde_json::json!(state.fabric_url));
            }
            Json(val)
        }
        Ok(resp) => Json(serde_json::json!({
            "online": false,
            "fabric_url": state.fabric_url,
            "error": format!("HTTP {}", resp.status())
        })),
        Err(e) => Json(serde_json::json!({
            "online": false,
            "fabric_url": state.fabric_url,
            "error": e.to_string()
        })),
    }
}

async fn handle_get_scope(State(state): State<Arc<DaemonState>>) -> Json<ScopePolicy> {
    let s = state.scope.lock().expect("scope lock").clone();
    Json(s)
}

async fn handle_put_scope(
    State(state): State<Arc<DaemonState>>,
    Json(next): Json<ScopePolicy>,
) -> Json<serde_json::Value> {
    let scope_path = state.paths.config_dir.join("scope.json");
    let _ = next.save(&scope_path);
    *state.scope.lock().expect("scope lock") = next.clone();

    let _ = state.audit.append(
        "user",
        "scope_policy_updated",
        &serde_json::json!({
            "engagement": next.engagement_name,
            "domains": next.allowed_domains,
            "cidrs": next.allowed_cidrs,
            "block_out_of_scope": next.block_out_of_scope,
            "max_rps": next.max_rps
        }),
    );

    // Best-effort sync to running Go fabric
    let synced = forward_json(
        &state,
        reqwest::Method::PUT,
        "/api/scope",
        serde_json::to_value(&next).ok(),
    )
    .await
    .is_ok();

    Json(serde_json::json!({
        "scope": next,
        "fabric_synced": synced
    }))
}

#[derive(Debug, Deserialize)]
struct CheckScopeReq {
    target: String,
    #[serde(default)]
    risk_tier: Option<RiskTier>,
}

async fn handle_check_scope(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<CheckScopeReq>,
) -> Json<serde_json::Value> {
    let scope = state.scope.lock().expect("scope lock").clone();
    let dec = scope.check_target(&req.target, req.risk_tier);
    Json(serde_json::to_value(dec).unwrap_or_default())
}

async fn handle_proxy_config(
    State(state): State<Arc<DaemonState>>,
    Json(body): Json<serde_json::Value>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    forward_json(&state, reqwest::Method::POST, "/api/proxy/config", Some(body)).await
}

#[derive(Debug, Deserialize)]
struct HistoryQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    method: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    in_scope: String,
}

async fn handle_proxy_history(
    State(state): State<Arc<DaemonState>>,
    Query(qp): Query<HistoryQuery>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    let url = format!(
        "{}/api/proxy/history",
        state.fabric_url.trim_end_matches('/')
    );
    let resp = state
        .http
        .get(&url)
        .query(&[
            ("q", qp.q.as_str()),
            ("method", qp.method.as_str()),
            ("status", qp.status.as_str()),
            ("in_scope", qp.in_scope.as_str()),
        ])
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(fabric_err)?;
    let status = StatusCode::from_u16(resp.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let val = resp
        .json::<serde_json::Value>()
        .await
        .unwrap_or_else(|_| serde_json::json!({ "items": [], "total": 0 }));
    Ok((status, Json(val)))
}

async fn handle_clear_history(
    State(state): State<Arc<DaemonState>>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    forward_json(&state, reqwest::Method::DELETE, "/api/proxy/history", None).await
}

async fn handle_ca_cert(State(state): State<Arc<DaemonState>>) -> impl IntoResponse {
    let url = format!(
        "{}/api/proxy/ca.crt",
        state.fabric_url.trim_end_matches('/')
    );
    match state.http.get(&url).timeout(Duration::from_secs(5)).send().await {
        Ok(resp) if resp.status().is_success() => {
            let bytes = resp.bytes().await.unwrap_or_default();
            (
                StatusCode::OK,
                [
                    ("content-type", "application/x-pem-file"),
                    (
                        "content-disposition",
                        "attachment; filename=\"crenel-root-ca.crt\"",
                    ),
                ],
                bytes.to_vec(),
            )
                .into_response()
        }
        _ => (
            StatusCode::BAD_GATEWAY,
            "crenel-fabric-go CA cert unavailable",
        )
            .into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct AskAgentReq {
    #[serde(default)]
    question: String,
    raw_request: String,
    #[serde(default)]
    raw_response: String,
}

fn redact_sensitive_headers(raw: &str) -> (String, usize) {
    let mut count = 0usize;
    let lines: Vec<String> = raw
        .lines()
        .map(|line| {
            let lower = line.to_ascii_lowercase();
            for prefix in ["authorization:", "cookie:", "set-cookie:", "x-api-key:", "proxy-authorization:"] {
                if lower.starts_with(prefix) {
                    count += 1;
                    let name = line.split(':').next().unwrap_or("Header");
                    return format!("{name}: [REDACTED:HEADER_SECRET]");
                }
            }
            line.to_string()
        })
        .collect();
    (lines.join("\n"), count)
}

async fn handle_ask_agent(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<AskAgentReq>,
) -> Json<serde_json::Value> {
    let (h_req, c1) = redact_sensitive_headers(&req.raw_request);
    let (h_res, c2) = redact_sensitive_headers(&req.raw_response);
    let dlp_req = redact(&h_req);
    let dlp_res = redact(&h_res);
    let total_redactions = c1 + c2 + dlp_req.total_redactions + dlp_res.total_redactions;

    let q = if req.question.trim().is_empty() {
        "Analyze this HTTP request/response for security issues (auth, headers, input handling, IDOR/BOLA risks) and suggest concrete fixes."
    } else {
        req.question.trim()
    };
    let prompt = format!(
        "{q}\n\n```http\n{}\n```\n\nResponse:\n```http\n{}\n```",
        dlp_req.redacted_text.chars().take(4000).collect::<String>(),
        dlp_res.redacted_text.chars().take(4000).collect::<String>()
    );

    let _ = state.audit.append(
        "user",
        "proxy_ask_agent_prepared",
        &serde_json::json!({ "redactions": total_redactions }),
    );

    Json(serde_json::json!({
        "prompt": prompt,
        "redactions": total_redactions,
        "dlp_categories": dlp_req.categories
    }))
}

async fn handle_list_intercepts(
    State(state): State<Arc<DaemonState>>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    forward_json(&state, reqwest::Method::GET, "/api/intercept", None).await
}

async fn handle_decide_intercept(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    let _ = state.audit.append(
        "user",
        "proxy_intercept_decision",
        &serde_json::json!({
            "id": id,
            "action": body.get("action").and_then(|v| v.as_str()).unwrap_or("forward")
        }),
    );
    forward_json(
        &state,
        reqwest::Method::POST,
        &format!("/api/intercept/{id}/decide"),
        Some(body),
    )
    .await
}

async fn handle_forward_all(
    State(state): State<Arc<DaemonState>>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    forward_json(
        &state,
        reqwest::Method::POST,
        "/api/intercept/forward-all",
        None,
    )
    .await
}

#[derive(Debug, Deserialize)]
struct RepeaterReq {
    #[serde(default = "default_http")]
    scheme: String,
    host: String,
    raw_request: String,
}

fn default_http() -> String {
    "http".into()
}

async fn handle_repeater_send(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<RepeaterReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    let scope = state.scope.lock().expect("scope lock").clone();
    let target = format!("{}://{}/", req.scheme, req.host.trim());
    let dec = scope.check_target(&target, Some(RiskTier::ActiveSafe));
    if !dec.allowed {
        let _ = state.audit.append(
            "crenel-scope",
            "repeater_blocked",
            &serde_json::json!({ "target": target, "reason": dec.reason }),
        );
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": format!("scope gate blocked: {}", dec.reason) })),
        ));
    }

    // Ensure Go fabric has current scope before sending.
    let _ = forward_json(
        &state,
        reqwest::Method::PUT,
        "/api/scope",
        serde_json::to_value(&scope).ok(),
    )
    .await;

    let _ = state.audit.append(
        "user",
        "repeater_send",
        &serde_json::json!({ "scheme": req.scheme, "host": req.host }),
    );
    forward_json(
        &state,
        reqwest::Method::POST,
        "/api/repeater/send",
        Some(serde_json::json!({
            "scheme": req.scheme,
            "host": req.host,
            "raw_request": req.raw_request
        })),
    )
    .await
}

#[derive(Debug, Deserialize)]
struct ToolsQuery {
    #[serde(default)]
    refresh: String,
}

async fn handle_list_tools(
    State(state): State<Arc<DaemonState>>,
    Query(qp): Query<ToolsQuery>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    let path = if qp.refresh == "true" {
        "/api/tools?refresh=true"
    } else {
        "/api/tools"
    };
    forward_json(&state, reqwest::Method::GET, path, None).await
}

async fn handle_list_jobs(
    State(state): State<Arc<DaemonState>>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    forward_json(&state, reqwest::Method::GET, "/api/jobs", None).await
}

#[derive(Debug, Deserialize)]
struct StartJobReq {
    tool_id: String,
    target: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    risk_tier: Option<RiskTier>,
}

async fn handle_start_job(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<StartJobReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    let scope = state.scope.lock().expect("scope lock").clone();
    let dec = scope.check_target(&req.target, req.risk_tier);
    if !dec.allowed {
        let _ = state.audit.append(
            "crenel-scope",
            "tool_job_blocked",
            &serde_json::json!({
                "tool_id": req.tool_id,
                "target": req.target,
                "reason": dec.reason
            }),
        );
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": format!("scope gate blocked: {}", dec.reason) })),
        ));
    }

    let _ = forward_json(
        &state,
        reqwest::Method::PUT,
        "/api/scope",
        serde_json::to_value(&scope).ok(),
    )
    .await;

    let _ = state.audit.append(
        "user",
        "tool_job_started",
        &serde_json::json!({
            "tool_id": req.tool_id,
            "target": req.target,
            "args": req.args
        }),
    );

    forward_json(
        &state,
        reqwest::Method::POST,
        "/api/jobs",
        Some(serde_json::json!({
            "tool_id": req.tool_id,
            "target": req.target,
            "args": req.args
        })),
    )
    .await
}

async fn handle_get_job(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    forward_json(
        &state,
        reqwest::Method::GET,
        &format!("/api/jobs/{id}"),
        None,
    )
    .await
}

async fn handle_cancel_job(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    forward_json(
        &state,
        reqwest::Method::POST,
        &format!("/api/jobs/{id}/cancel"),
        None,
    )
    .await
}

async fn handle_ingest_job(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    let (_, Json(job)) = forward_json(
        &state,
        reqwest::Method::GET,
        &format!("/api/jobs/{id}"),
        None,
    )
    .await?;
    let output = job
        .get("output")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let (fmt, items) = crenel_sec::parsers::parse_auto("auto", &output).map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": format!("could not auto-parse job output: {e}") })),
        )
    })?;
    let mut created = 0usize;
    let mut deduplicated = 0usize;
    for item in items {
        match state.storage.upsert_finding(item) {
            Ok((_, true)) => created += 1,
            Ok((_, false)) => deduplicated += 1,
            Err(e) => {
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error": e.to_string() })),
                ));
            }
        }
    }
    let _ = state.audit.append(
        "user",
        "job_output_ingested",
        &serde_json::json!({ "job_id": id, "format": fmt, "created": created, "deduplicated": deduplicated }),
    );
    Ok((
        StatusCode::OK,
        Json(serde_json::json!({
            "format": fmt,
            "created": created,
            "deduplicated": deduplicated
        })),
    ))
}

#[derive(Debug, Deserialize)]
struct BrowserLaunchReq {
    url: String,
    #[serde(default = "default_proxy_addr")]
    proxy_addr: String,
}

fn default_proxy_addr() -> String {
    std::env::var("CRENEL_PROXY_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into())
}

fn find_chromium_bin() -> Option<&'static str> {
    for bin in ["chromium", "google-chrome", "chromium-browser"] {
        if std::process::Command::new("which")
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

async fn handle_launch_proxied_browser(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<BrowserLaunchReq>,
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
            Json(serde_json::json!({ "error": format!("scope gate blocked browser launch: {}", dec.reason) })),
        ));
    }
    let Some(bin) = find_chromium_bin() else {
        return Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "chromium / google-chrome not found on PATH" })),
        ));
    };
    let profile_dir = state.paths.runtime_dir.join("chromium-lab");
    let _ = std::fs::create_dir_all(&profile_dir);

    let proxy_flag = format!("--proxy-server=http://{}", req.proxy_addr.trim());
    let data_flag = format!("--user-data-dir={}", profile_dir.display());
    std::process::Command::new(bin)
        .args([
            proxy_flag.as_str(),
            data_flag.as_str(),
            "--no-first-run",
            "--no-default-browser-check",
            target,
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("failed to launch {bin}: {e}") })),
            )
        })?;

    let _ = state.audit.append(
        "user",
        "proxied_browser_launched",
        &serde_json::json!({ "url": target, "proxy": req.proxy_addr, "bin": bin }),
    );
    Ok(Json(serde_json::json!({
        "ok": true,
        "binary": bin,
        "url": target,
        "proxy_addr": req.proxy_addr,
        "profile_dir": profile_dir.display().to_string()
    })))
}
