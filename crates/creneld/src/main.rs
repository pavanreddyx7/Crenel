use std::collections::HashMap;
use std::convert::Infallible;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::{Method, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::IntoResponse;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use chrono::Utc;
use crenel_core::{
    AppSettings, CrenelPaths, EffortLevel, ProviderConfig, ProviderId, APP_VERSION,
    DEFAULT_DAEMON_ADDR,
};
use crenel_llm::{
    pricing, stream_chat, test_provider, ChatMessage, UnifiedChatRequest, UnifiedStreamEvent,
};
use crenel_vault::{mask_secret, SecretVault};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::sync::CancellationToken;
use tower_http::cors::{Any, CorsLayer};
use tracing::{info, warn};

#[derive(Clone)]
pub struct DaemonState {
    pub paths: CrenelPaths,
    pub vault: Arc<SecretVault>,
    pub http: reqwest::Client,
    pub csrf_token: String,
    pub settings: Arc<Mutex<AppSettings>>,
    pub providers: Arc<Mutex<Vec<ProviderConfig>>>,
    pub usage_path: PathBuf,
    pub active_cancels: Arc<Mutex<HashMap<String, CancellationToken>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageEntry {
    pub timestamp: String,
    pub provider_id: String,
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub estimated_cost_usd: f64,
}

#[derive(Debug, Serialize)]
struct UsageSummaryResp {
    total_requests: usize,
    total_input_tokens: u64,
    total_output_tokens: u64,
    total_cost_usd: f64,
    by_provider: HashMap<String, f64>,
    recent: Vec<UsageEntry>,
}

#[derive(Debug, Deserialize)]
struct UpdateProviderReq {
    base_url: Option<String>,
    headers: Option<HashMap<String, String>>,
    enabled: Option<bool>,
    display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SetKeyReq {
    api_key: String,
}

#[derive(Debug, Deserialize)]
struct StreamChatReq {
    #[serde(default)]
    session_id: Option<String>,
    provider_id: ProviderId,
    model: String,
    #[serde(default)]
    effort: EffortLevel,
    messages: Vec<ChatMessage>,
    #[serde(default)]
    max_tokens: Option<u32>,
    #[serde(default)]
    use_fallback: bool,
}

fn vault_key_name(id: &ProviderId) -> String {
    format!("provider.{}.api_key", id.as_str())
}

fn load_or_default_settings(paths: &CrenelPaths) -> AppSettings {
    let p = paths.config_dir.join("settings.json");
    fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_settings_disk(paths: &CrenelPaths, s: &AppSettings) {
    let p = paths.config_dir.join("settings.json");
    if let Ok(json) = serde_json::to_string_pretty(s) {
        let _ = fs::write(p, json);
    }
}

fn load_or_default_providers(paths: &CrenelPaths, vault: &SecretVault) -> Vec<ProviderConfig> {
    let p = paths.config_dir.join("providers.json");
    let mut list: Vec<ProviderConfig> = fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| {
            ProviderId::all()
                .into_iter()
                .map(ProviderConfig::default_for)
                .collect()
        });
    for id in ProviderId::all() {
        if !list.iter().any(|c| c.id == id) {
            list.push(ProviderConfig::default_for(id));
        }
    }
    for cfg in &mut list {
        if cfg.id.is_local() {
            cfg.has_key = true;
            cfg.key_preview = Some("no key needed".into());
        } else if let Ok(Some(secret)) = vault.get(&vault_key_name(&cfg.id)) {
            cfg.has_key = true;
            cfg.key_preview = Some(mask_secret(&secret));
        } else {
            cfg.has_key = false;
            cfg.key_preview = None;
        }
    }
    list
}

fn save_providers_disk(paths: &CrenelPaths, list: &[ProviderConfig]) {
    let p = paths.config_dir.join("providers.json");
    if let Ok(json) = serde_json::to_string_pretty(list) {
        let _ = fs::write(p, json);
    }
}

fn append_usage(path: &PathBuf, entry: &UsageEntry) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        if let Ok(line) = serde_json::to_string(entry) {
            let _ = writeln!(file, "{line}");
        }
    }
}

fn read_usage(path: &PathBuf) -> Vec<UsageEntry> {
    let Ok(file) = fs::File::open(path) else {
        return Vec::new();
    };
    BufReader::new(file)
        .lines()
        .filter_map(|l| l.ok())
        .filter_map(|l| serde_json::from_str::<UsageEntry>(&l).ok())
        .collect()
}

fn bwrap_available() -> bool {
    std::process::Command::new("which")
        .arg("bwrap")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn gen_token() -> String {
    let mut b = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut b);
    hex::encode(b)
}

pub fn build_router(state: Arc<DaemonState>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers(Any);

    Router::new()
        .route("/api/health", get(handle_health))
        .route("/api/settings", get(handle_get_settings).put(handle_put_settings))
        .route("/api/providers", get(handle_list_providers))
        .route("/api/providers/{id}", put(handle_update_provider))
        .route(
            "/api/providers/{id}/key",
            post(handle_set_key).delete(handle_delete_key),
        )
        .route("/api/providers/{id}/test", post(handle_test_provider))
        .route("/api/models", get(handle_list_models))
        .route("/api/chat/stream", post(handle_chat_stream))
        .route("/api/chat/stop/{session_id}", post(handle_stop_stream))
        .route("/api/usage", get(handle_usage))
        .route("/api/usage/csv", get(handle_usage_csv))
        .layer(cors)
        .with_state(state)
}

async fn handle_health(State(state): State<Arc<DaemonState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "ok": true,
        "service": "creneld",
        "version": APP_VERSION,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "bwrap_available": bwrap_available(),
        "config_dir": state.paths.config_dir.display().to_string(),
        "data_dir": state.paths.data_dir.display().to_string(),
        "csrf_header": "x-crenel-csrf-token",
    }))
}

async fn handle_get_settings(State(state): State<Arc<DaemonState>>) -> Json<AppSettings> {
    Json(state.settings.lock().expect("settings lock").clone())
}

async fn handle_put_settings(
    State(state): State<Arc<DaemonState>>,
    Json(next): Json<AppSettings>,
) -> Json<AppSettings> {
    *state.settings.lock().expect("settings lock") = next.clone();
    save_settings_disk(&state.paths, &next);
    Json(next)
}

async fn handle_list_providers(State(state): State<Arc<DaemonState>>) -> Json<Vec<ProviderConfig>> {
    Json(state.providers.lock().expect("providers lock").clone())
}

async fn handle_update_provider(
    State(state): State<Arc<DaemonState>>,
    Path(id_str): Path<String>,
    Json(req): Json<UpdateProviderReq>,
) -> Result<Json<ProviderConfig>, StatusCode> {
    let id = ProviderId::from_str_lossy(&id_str).ok_or(StatusCode::BAD_REQUEST)?;
    let mut list = state.providers.lock().expect("providers lock");
    let cfg = list
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or(StatusCode::NOT_FOUND)?;
    if let Some(url) = req.base_url {
        cfg.base_url = url.trim().to_string();
    }
    if let Some(headers) = req.headers {
        cfg.headers = headers;
    }
    if let Some(enabled) = req.enabled {
        cfg.enabled = enabled;
    }
    if let Some(name) = req.display_name {
        if !name.trim().is_empty() {
            cfg.display_name = name.trim().to_string();
        }
    }
    let out = cfg.clone();
    save_providers_disk(&state.paths, &list);
    Ok(Json(out))
}

async fn handle_set_key(
    State(state): State<Arc<DaemonState>>,
    Path(id_str): Path<String>,
    Json(req): Json<SetKeyReq>,
) -> Result<Json<ProviderConfig>, (StatusCode, String)> {
    let id = ProviderId::from_str_lossy(&id_str)
        .ok_or((StatusCode::BAD_REQUEST, "unknown provider".into()))?;
    if req.api_key.trim().is_empty() {
        return Err((StatusCode::BAD_REQUEST, "api_key cannot be empty".into()));
    }
    state
        .vault
        .set(&vault_key_name(&id), &req.api_key)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let mut list = state.providers.lock().expect("providers lock");
    let cfg = list
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or((StatusCode::NOT_FOUND, "provider not found".into()))?;
    cfg.has_key = true;
    cfg.key_preview = Some(mask_secret(&req.api_key));
    cfg.last_error = None;
    let out = cfg.clone();
    save_providers_disk(&state.paths, &list);
    Ok(Json(out))
}

async fn handle_delete_key(
    State(state): State<Arc<DaemonState>>,
    Path(id_str): Path<String>,
) -> Result<Json<ProviderConfig>, (StatusCode, String)> {
    let id = ProviderId::from_str_lossy(&id_str)
        .ok_or((StatusCode::BAD_REQUEST, "unknown provider".into()))?;
    let _ = state.vault.delete(&vault_key_name(&id));
    let mut list = state.providers.lock().expect("providers lock");
    let cfg = list
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or((StatusCode::NOT_FOUND, "provider not found".into()))?;
    cfg.has_key = cfg.id.is_local();
    cfg.key_preview = if cfg.id.is_local() {
        Some("no key needed".into())
    } else {
        None
    };
    cfg.discovered_models.clear();
    let out = cfg.clone();
    save_providers_disk(&state.paths, &list);
    Ok(Json(out))
}

async fn handle_test_provider(
    State(state): State<Arc<DaemonState>>,
    Path(id_str): Path<String>,
) -> Result<Json<crenel_llm::TestConnectionResult>, StatusCode> {
    let id = ProviderId::from_str_lossy(&id_str).ok_or(StatusCode::BAD_REQUEST)?;
    let cfg = state
        .providers
        .lock()
        .expect("providers lock")
        .iter()
        .find(|c| c.id == id)
        .cloned()
        .ok_or(StatusCode::NOT_FOUND)?;
    let key = if cfg.id.is_local() {
        None
    } else {
        state.vault.get(&vault_key_name(&id)).ok().flatten()
    };

    let result = test_provider(&state.http, &cfg, key).await;

    let mut list = state.providers.lock().expect("providers lock");
    if let Some(c) = list.iter_mut().find(|x| x.id == id) {
        c.last_checked_at = Some(Utc::now().to_rfc3339());
        c.last_latency_ms = Some(result.latency_ms);
        c.last_error = result.error.clone();
        if result.ok && !result.models.is_empty() {
            c.discovered_models = result.models.clone();
        }
    }
    save_providers_disk(&state.paths, &list);
    Ok(Json(result))
}

async fn handle_list_models(State(state): State<Arc<DaemonState>>) -> Json<serde_json::Value> {
    let list = state.providers.lock().expect("providers lock").clone();
    let mut items = Vec::new();
    for cfg in list {
        let models: Vec<String> = if !cfg.discovered_models.is_empty() {
            cfg.discovered_models.clone()
        } else {
            pricing::suggested_models(cfg.id.as_str())
                .into_iter()
                .map(|s| s.to_string())
                .collect()
        };
        for m in models {
            let p = pricing::lookup_price(cfg.id.as_str(), &m);
            items.push(serde_json::json!({
                "provider_id": cfg.id.as_str(),
                "provider_name": cfg.display_name,
                "model": m,
                "has_key": cfg.has_key,
                "is_local": cfg.id.is_local(),
                "input_per_1m": p.input_per_1m,
                "output_per_1m": p.output_per_1m,
            }));
        }
    }
    Json(serde_json::json!({ "models": items }))
}

async fn handle_stop_stream(
    State(state): State<Arc<DaemonState>>,
    Path(session_id): Path<String>,
) -> Json<serde_json::Value> {
    let stopped = {
        let map = state.active_cancels.lock().expect("cancels lock");
        if let Some(tok) = map.get(&session_id) {
            tok.cancel();
            true
        } else {
            false
        }
    };
    Json(serde_json::json!({ "stopped": stopped }))
}

async fn handle_chat_stream(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<StreamChatReq>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let settings = state.settings.lock().expect("settings lock").clone();
    let session_id = req.session_id.unwrap_or_else(|| "default".into());
    let cancel = CancellationToken::new();
    {
        let mut map = state.active_cancels.lock().expect("cancels lock");
        if let Some(prev) = map.insert(session_id.clone(), cancel.clone()) {
            prev.cancel();
        }
    }

    let (sse_tx, sse_rx) = mpsc::channel::<Result<Event, Infallible>>(128);
    let state_bg = state.clone();

    tokio::spawn(async move {
        // Local-Only Privacy Lock check
        if settings.local_only && !req.provider_id.is_local() {
            let _ = sse_tx
                .send(Ok(Event::default().event("error").data(
                    serde_json::json!({
                        "code": "local_only_lock",
                        "message": "Local-Only Privacy Lock is enabled — switch to Ollama or disable Local-Only in Settings."
                    })
                    .to_string(),
                )))
                .await;
            return;
        }

        // Pre-send DLP redaction for cloud providers
        let mut sanitized_msgs = req.messages.clone();
        let mut total_redactions = 0usize;
        let mut redaction_cats = Vec::new();
        if settings.dlp_enabled && !req.provider_id.is_local() {
            for m in &mut sanitized_msgs {
                let rep = crenel_dlp::redact(&m.content);
                if rep.total_redactions > 0 {
                    m.content = rep.redacted_text;
                    total_redactions += rep.total_redactions;
                    for c in rep.categories {
                        if !redaction_cats.contains(&c) {
                            redaction_cats.push(c);
                        }
                    }
                }
            }
            if total_redactions > 0 {
                let _ = sse_tx
                    .send(Ok(Event::default().event("dlp").data(
                        serde_json::json!({
                            "redactions": total_redactions,
                            "categories": redaction_cats
                        })
                        .to_string(),
                    )))
                    .await;
            }
        }

        let mut candidates = vec![(req.provider_id.clone(), req.model.clone())];
        if req.use_fallback {
            for fb in &settings.fallback_chain {
                if fb != &req.provider_id && (!settings.local_only || fb.is_local()) {
                    let fb_model = pricing::suggested_models(fb.as_str())
                        .first()
                        .copied()
                        .unwrap_or("default")
                        .to_string();
                    candidates.push((fb.clone(), fb_model));
                }
            }
        }

        for (idx, (pid, model_name)) in candidates.iter().enumerate() {
            let cfg_opt = state_bg
                .providers
                .lock()
                .expect("providers lock")
                .iter()
                .find(|c| &c.id == pid)
                .cloned();
            let Some(cfg) = cfg_opt else { continue };
            let key = if cfg.id.is_local() {
                None
            } else {
                state_bg.vault.get(&vault_key_name(pid)).ok().flatten()
            };
            if !cfg.id.is_local() && key.is_none() && idx > 0 {
                continue; // skip unconfigured fallback providers
            }

            if idx > 0 {
                let _ = sse_tx
                    .send(Ok(Event::default().event("fallback").data(
                        serde_json::json!({
                            "provider_id": pid.as_str(),
                            "model": model_name
                        })
                        .to_string(),
                    )))
                    .await;
            }

            let (ev_tx, mut ev_rx) = mpsc::channel::<UnifiedStreamEvent>(128);
            let http = state_bg.http.clone();
            let cancel_c = cancel.clone();
            let chat_req = UnifiedChatRequest {
                provider_id: pid.clone(),
                model: model_name.clone(),
                effort: req.effort,
                messages: sanitized_msgs.clone(),
                max_tokens: req.max_tokens,
            };
            tokio::spawn(async move {
                stream_chat(&http, &cfg, key, chat_req, ev_tx, cancel_c).await;
            });

            let mut failed_early = false;
            let mut emitted_text = false;
            while let Some(ev) = ev_rx.recv().await {
                match ev {
                    UnifiedStreamEvent::ThoughtDelta { delta } => {
                        let _ = sse_tx
                            .send(Ok(Event::default()
                                .event("thought")
                                .data(serde_json::json!({ "delta": delta }).to_string())))
                            .await;
                    }
                    UnifiedStreamEvent::TextDelta { delta } => {
                        emitted_text = true;
                        let _ = sse_tx
                            .send(Ok(Event::default()
                                .event("text")
                                .data(serde_json::json!({ "delta": delta }).to_string())))
                            .await;
                    }
                    UnifiedStreamEvent::Usage {
                        input_tokens,
                        output_tokens,
                        estimated_cost_usd,
                    } => {
                        append_usage(
                            &state_bg.usage_path,
                            &UsageEntry {
                                timestamp: Utc::now().to_rfc3339(),
                                provider_id: pid.as_str().into(),
                                model: model_name.clone(),
                                input_tokens,
                                output_tokens,
                                estimated_cost_usd,
                            },
                        );
                        let _ = sse_tx
                            .send(Ok(Event::default().event("usage").data(
                                serde_json::json!({
                                    "provider_id": pid.as_str(),
                                    "model": model_name,
                                    "input_tokens": input_tokens,
                                    "output_tokens": output_tokens,
                                    "estimated_cost_usd": estimated_cost_usd
                                })
                                .to_string(),
                            )))
                            .await;
                    }
                    UnifiedStreamEvent::Finish { reason } => {
                        let _ = sse_tx
                            .send(Ok(Event::default()
                                .event("finish")
                                .data(serde_json::json!({ "reason": reason }).to_string())))
                            .await;
                    }
                    UnifiedStreamEvent::Error { code, message } => {
                        if !emitted_text && idx + 1 < candidates.len() && req.use_fallback {
                            failed_early = true;
                            break;
                        }
                        let _ = sse_tx
                            .send(Ok(Event::default().event("error").data(
                                serde_json::json!({ "code": code, "message": message }).to_string(),
                            )))
                            .await;
                    }
                }
            }
            if !failed_early {
                break;
            }
        }

        state_bg
            .active_cancels
            .lock()
            .expect("cancels lock")
            .remove(&session_id);
    });

    Sse::new(ReceiverStream::new(sse_rx)).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    )
}

async fn handle_usage(State(state): State<Arc<DaemonState>>) -> Json<UsageSummaryResp> {
    let entries = read_usage(&state.usage_path);
    let mut by_provider: HashMap<String, f64> = HashMap::new();
    let mut total_in = 0u64;
    let mut total_out = 0u64;
    let mut total_cost = 0.0;
    for e in &entries {
        total_in += e.input_tokens;
        total_out += e.output_tokens;
        total_cost += e.estimated_cost_usd;
        *by_provider.entry(e.provider_id.clone()).or_insert(0.0) += e.estimated_cost_usd;
    }
    let recent: Vec<UsageEntry> = entries.into_iter().rev().take(25).collect();
    Json(UsageSummaryResp {
        total_requests: recent.len(),
        total_input_tokens: total_in,
        total_output_tokens: total_out,
        total_cost_usd: total_cost,
        by_provider,
        recent,
    })
}

async fn handle_usage_csv(State(state): State<Arc<DaemonState>>) -> impl IntoResponse {
    let entries = read_usage(&state.usage_path);
    let mut csv = String::from("timestamp,provider_id,model,input_tokens,output_tokens,estimated_cost_usd\n");
    for e in entries {
        csv.push_str(&format!(
            "{},{},{},{},{},{:.6}\n",
            e.timestamp, e.provider_id, e.model, e.input_tokens, e.output_tokens, e.estimated_cost_usd
        ));
    }
    (
        StatusCode::OK,
        [("content-type", "text/csv; charset=utf-8")],
        csv,
    )
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "creneld=info,tower_http=warn".into()),
        )
        .init();

    let paths = CrenelPaths::resolve();
    if let Err(err) = paths.ensure_dirs() {
        warn!("failed to ensure XDG dirs: {}", err);
    }

    let vault = Arc::new(SecretVault::open(&paths.config_dir)?);
    let settings = Arc::new(Mutex::new(load_or_default_settings(&paths)));
    let providers = Arc::new(Mutex::new(load_or_default_providers(&paths, &vault)));
    let csrf_token = gen_token();
    let token_path = paths.runtime_dir.join("creneld.token");
    let _ = fs::write(&token_path, &csrf_token);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&token_path, fs::Permissions::from_mode(0o600));
    }

    let bind = std::env::var("CRENEL_DAEMON_ADDR").unwrap_or_else(|_| DEFAULT_DAEMON_ADDR.into());
    let addr: SocketAddr = bind.parse()?;
    if !addr.ip().is_loopback() {
        anyhow::bail!("refusing to bind creneld to non-loopback address: {addr}");
    }

    let state = Arc::new(DaemonState {
        usage_path: paths.data_dir.join("usage.jsonl"),
        paths,
        vault,
        http: reqwest::Client::new(),
        csrf_token,
        settings,
        providers,
        active_cancels: Arc::new(Mutex::new(HashMap::new())),
    });

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    info!("creneld v{} listening on http://{}", APP_VERSION, addr);
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    fn test_state() -> Arc<DaemonState> {
        let tmp = std::env::temp_dir().join(format!("creneld-test-{}", rand::random::<u64>()));
        let paths = CrenelPaths::from_root(&tmp);
        paths.ensure_dirs().unwrap();
        let vault = Arc::new(SecretVault::open(&paths.config_dir).unwrap());
        let providers = Arc::new(Mutex::new(load_or_default_providers(&paths, &vault)));
        Arc::new(DaemonState {
            usage_path: paths.data_dir.join("usage.jsonl"),
            paths,
            vault,
            http: reqwest::Client::new(),
            csrf_token: "test-csrf".into(),
            settings: Arc::new(Mutex::new(AppSettings::default())),
            providers,
            active_cancels: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    #[tokio::test]
    async fn health_and_vault_key_lifecycle() {
        let state = test_state();
        let app = build_router(state.clone());

        let h = app
            .clone()
            .oneshot(Request::builder().uri("/api/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(h.status(), StatusCode::OK);

        let set_key = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/providers/openai/key")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"api_key":"sk-proj-1234567890abcdef"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(set_key.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(set_key.into_body(), 1024 * 64).await.unwrap();
        let cfg: ProviderConfig = serde_json::from_slice(&bytes).unwrap();
        assert!(cfg.has_key);
        assert_eq!(cfg.key_preview.as_deref(), Some("sk-p...cdef"));

        let del = app
            .oneshot(
                Request::builder()
                    .method(Method::DELETE)
                    .uri("/api/providers/openai/key")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del.status(), StatusCode::OK);
        let _ = fs::remove_dir_all(state.paths.config_dir.parent().unwrap());
    }
}
