use std::collections::HashMap;
use std::convert::Infallible;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::{Method, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::IntoResponse;
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use chrono::Utc;
use crenel_core::{
    AppSettings, CrenelPaths, EffortLevel, ProviderConfig, ProviderId, APP_VERSION,
    DEFAULT_DAEMON_ADDR,
};
use crenel_llm::{
    pricing, stream_chat, test_provider, ChatMessage, UnifiedChatRequest, UnifiedStreamEvent,
};
use crenel_storage::{
    ArtifactRecord, AttachmentMeta, Conversation, ConversationPatch, CrenelStorage, EngagementInfo,
    MessageRecord, Project, TranscriptEntry,
};
use crenel_audit::AuditLog;
use crenel_policy::{default_rules, PermissionRule};
use crenel_scheduler::SchedulerStore;
use crenel_scope::ScopePolicy;
use crenel_vault::{mask_secret, SecretVault};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::sync::CancellationToken;
use tower_http::cors::{Any, CorsLayer};
use tracing::{info, warn};

mod l3;
mod l4;
mod l5;
mod s2;
mod s2_hub;
mod s3_agent;
mod s3_browser;
mod s3_hardening;

#[derive(Clone)]
pub struct DaemonState {
    pub paths: CrenelPaths,
    pub vault: Arc<SecretVault>,
    pub storage: Arc<CrenelStorage>,
    pub audit: Arc<AuditLog>,
    pub scheduler: Arc<SchedulerStore>,
    pub scope: Arc<Mutex<ScopePolicy>>,
    pub fabric_url: String,
    pub policy_rules: Arc<Mutex<Vec<PermissionRule>>>,
    pub approvals: Arc<Mutex<Vec<l3::PendingApproval>>>,
    pub subagents: Arc<Mutex<Vec<l4::SubagentRecord>>>,
    pub tasks: Arc<Mutex<Vec<l4::BackgroundTask>>>,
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
struct CreateProjectReq {
    name: String,
    root_path: String,
}

#[derive(Debug, Deserialize)]
struct CreateEngagementReq {
    name: String,
    #[serde(default)]
    description: String,
}

#[derive(Debug, Deserialize)]
struct CreateConvReq {
    #[serde(default)]
    title: String,
    project_id: Option<String>,
    provider_id: Option<ProviderId>,
    model_id: Option<String>,
    effort: Option<EffortLevel>,
}

#[derive(Debug, Deserialize)]
struct ListConvQuery {
    #[serde(default)]
    include_archived: bool,
    project_id: Option<String>,
    q: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TranscriptQuery {
    #[serde(default)]
    full: bool,
}

#[derive(Debug, Deserialize)]
struct CreateArtifactReq {
    conv_id: String,
    title: String,
    #[serde(default = "default_art_kind")]
    kind: String,
    content: String,
    #[serde(default)]
    request_feedback: bool,
}

#[derive(Debug, Deserialize)]
struct PatchArtifactReq {
    status: String,
}

#[derive(Debug, Deserialize)]
struct StreamChatReq {
    #[serde(default)]
    conv_id: Option<String>,
    #[serde(default)]
    session_id: Option<String>,
    provider_id: ProviderId,
    model: String,
    #[serde(default)]
    effort: EffortLevel,
    messages: Vec<ChatMessage>,
    #[serde(default)]
    attachments: Vec<AttachmentMeta>,
    #[serde(default)]
    max_tokens: Option<u32>,
    #[serde(default)]
    use_fallback: bool,
}

fn default_art_kind() -> String {
    "markdown".into()
}

fn vault_key_name(id: &ProviderId) -> String {
    format!("provider.{}.api_key", id.as_str())
}

fn internal_err<E: std::fmt::Display>(e: E) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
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

fn auto_title(text: &str) -> String {
    let clean = text.trim().replace('\n', " ");
    if clean.chars().count() > 48 {
        clean.chars().take(48).collect::<String>() + "…"
    } else if clean.is_empty() {
        "New Conversation".into()
    } else {
        clean
    }
}

pub fn build_router(state: Arc<DaemonState>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers(Any);

    Router::new()
        .route("/api/health", get(handle_health))
        .route("/api/settings", get(handle_get_settings).put(handle_put_settings))
        // L1 Providers & Models
        .route("/api/providers", get(handle_list_providers))
        .route("/api/providers/{id}", put(handle_update_provider))
        .route(
            "/api/providers/{id}/key",
            post(handle_set_key).delete(handle_delete_key),
        )
        .route("/api/providers/{id}/test", post(handle_test_provider))
        .route("/api/models", get(handle_list_models))
        .route("/api/usage", get(handle_usage))
        .route("/api/usage/csv", get(handle_usage_csv))
        // L2 Projects
        .route("/api/projects", get(handle_list_projects).post(handle_create_project))
        .route("/api/projects/{id}", delete(handle_delete_project))
        // S4-P1c Isolated Engagements
        .route(
            "/api/engagements",
            get(handle_list_engagements).post(handle_create_engagement),
        )
        .route("/api/engagements/active", get(handle_active_engagement))
        .route(
            "/api/engagements/{id}/activate",
            post(handle_activate_engagement),
        )
        // L2 Conversations (FTS5 search, fork, compact, transcripts)
        .route(
            "/api/conversations",
            get(handle_list_conversations).post(handle_create_conversation),
        )
        .route(
            "/api/conversations/{id}",
            get(handle_get_conversation)
                .patch(handle_patch_conversation)
                .delete(handle_delete_conversation),
        )
        .route("/api/conversations/{id}/messages", get(handle_list_messages))
        .route("/api/conversations/{id}/transcript", get(handle_get_transcript))
        .route("/api/conversations/{id}/compact", post(handle_compact_conversation))
        .route("/api/conversations/{id}/fork", post(handle_fork_conversation))
        .route("/api/conversations/{id}/artifacts", get(handle_list_artifacts))
        // L2 Artifacts
        .route("/api/artifacts", post(handle_create_artifact))
        .route(
            "/api/artifacts/{id}",
            patch(handle_patch_artifact).delete(handle_delete_artifact),
        )
        // Streaming chat
        .route("/api/chat/stream", post(handle_chat_stream))
        .route("/api/chat/stop/{session_id}", post(handle_stop_stream))
        .merge(l3::routes())
        .merge(l4::routes())
        .merge(l5::routes())
        .merge(s2::routes())
        .merge(s2_hub::routes())
        .merge(s3_agent::routes())
        .merge(s3_browser::routes())
        .merge(s3_hardening::routes())
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            s3_hardening::csrf_middleware,
        ))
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
        .map_err(internal_err)?;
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

async fn probe_ollama_models(http: &reqwest::Client, base_url: &str) -> Option<Vec<String>> {
    let url = format!("{}/api/tags", base_url.trim_end_matches('/'));
    let resp = http
        .get(&url)
        .timeout(Duration::from_millis(400))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body: serde_json::Value = resp.json().await.ok()?;
    let models = body
        .get("models")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("name").and_then(|v| v.as_str()).map(String::from))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Some(models)
}

async fn handle_list_models(State(state): State<Arc<DaemonState>>) -> Json<serde_json::Value> {
    let list = state.providers.lock().expect("providers lock").clone();
    let mut items = Vec::new();
    for cfg in list {
        if !cfg.enabled {
            continue;
        }
        let models: Vec<String> = if cfg.id.is_local() {
            match probe_ollama_models(&state.http, &cfg.base_url).await {
                Some(live) if !live.is_empty() => live,
                _ => continue,
            }
        } else {
            if !cfg.has_key {
                continue;
            }
            let mut m: Vec<String> = if !cfg.discovered_models.is_empty() {
                cfg.discovered_models.clone()
            } else {
                pricing::suggested_models(cfg.id.as_str())
                    .into_iter()
                    .map(|s| s.to_string())
                    .collect()
            };
            if cfg.id == ProviderId::Openrouter && !m.iter().any(|x| x == "openrouter/free") {
                m.insert(0, "openrouter/free".to_string());
            }
            m
        };
        for m in models {
            let p = pricing::lookup_price(cfg.id.as_str(), &m);
            items.push(serde_json::json!({
                "provider_id": cfg.id.as_str(),
                "provider_name": cfg.display_name,
                "model": m,
                "has_key": true,
                "connected": true,
                "is_local": cfg.id.is_local(),
                "input_per_1m": p.input_per_1m,
                "output_per_1m": p.output_per_1m,
            }));
        }
    }
    Json(serde_json::json!({ "models": items }))
}

// --- L2 Projects ---

async fn handle_list_projects(
    State(state): State<Arc<DaemonState>>,
) -> Result<Json<Vec<Project>>, (StatusCode, String)> {
    state.storage.list_projects().map(Json).map_err(internal_err)
}

async fn handle_create_project(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<CreateProjectReq>,
) -> Result<(StatusCode, Json<Project>), (StatusCode, String)> {
    let p = state
        .storage
        .create_project(&req.name, &req.root_path)
        .map_err(internal_err)?;
    Ok((StatusCode::CREATED, Json(p)))
}

// --- S4-P1c Isolated Engagements ---

async fn handle_list_engagements(State(state): State<Arc<DaemonState>>) -> Json<serde_json::Value> {
    let list = state.storage.list_engagements();
    let active_id = state.storage.active_engagement_id();
    Json(serde_json::json!({
        "active_engagement_id": active_id,
        "engagements": list,
    }))
}

async fn handle_active_engagement(
    State(state): State<Arc<DaemonState>>,
) -> Result<Json<EngagementInfo>, StatusCode> {
    state
        .storage
        .list_engagements()
        .into_iter()
        .find(|e| e.active)
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn handle_create_engagement(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<CreateEngagementReq>,
) -> Result<(StatusCode, Json<EngagementInfo>), (StatusCode, String)> {
    let default_scope = serde_json::to_string_pretty(&ScopePolicy::default()).ok();
    let info = state
        .storage
        .create_engagement(&req.name, &req.description, default_scope.as_deref())
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let _ = state.audit.append(
        "user",
        "engagement_created",
        &serde_json::json!({ "id": info.id, "name": info.name }),
    );
    Ok((StatusCode::CREATED, Json(info)))
}

async fn handle_activate_engagement(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<EngagementInfo>, (StatusCode, String)> {
    let info = state
        .storage
        .switch_engagement(&id)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let scope_path = PathBuf::from(&info.scope_path);
    let next_scope = if scope_path.exists() {
        ScopePolicy::load(&scope_path)
    } else {
        let s = ScopePolicy::default();
        let _ = s.save(&scope_path);
        s
    };
    *state.scope.lock().expect("scope lock") = next_scope;
    let _ = state.audit.append(
        "user",
        "engagement_activated",
        &serde_json::json!({ "id": info.id, "db_path": info.db_path }),
    );
    Ok(Json(info))
}

async fn handle_delete_project(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    let ok = state.storage.delete_project(&id).map_err(internal_err)?;
    Ok(if ok { StatusCode::NO_CONTENT } else { StatusCode::NOT_FOUND })
}

// --- L2 Conversations ---

async fn handle_list_conversations(
    State(state): State<Arc<DaemonState>>,
    Query(q): Query<ListConvQuery>,
) -> Result<Json<Vec<Conversation>>, (StatusCode, String)> {
    state
        .storage
        .list_conversations(q.include_archived, q.project_id.as_deref(), q.q.as_deref())
        .map(Json)
        .map_err(internal_err)
}

async fn handle_create_conversation(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<CreateConvReq>,
) -> Result<(StatusCode, Json<Conversation>), (StatusCode, String)> {
    let settings = state.settings.lock().expect("settings lock").clone();
    let provider = req.provider_id.unwrap_or(settings.default_provider);
    let model = req.model_id.unwrap_or(settings.default_model);
    let effort = req.effort.unwrap_or(settings.default_effort);
    let conv = state
        .storage
        .create_conversation(
            &req.title,
            req.project_id.as_deref(),
            provider.as_str(),
            &model,
            effort.as_str(),
        )
        .map_err(internal_err)?;
    Ok((StatusCode::CREATED, Json(conv)))
}

async fn handle_get_conversation(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<Conversation>, (StatusCode, String)> {
    match state.storage.get_conversation(&id).map_err(internal_err)? {
        Some(c) => Ok(Json(c)),
        None => Err((StatusCode::NOT_FOUND, "conversation not found".into())),
    }
}

async fn handle_patch_conversation(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
    Json(patch): Json<ConversationPatch>,
) -> Result<Json<Conversation>, (StatusCode, String)> {
    match state
        .storage
        .update_conversation(&id, patch)
        .map_err(internal_err)?
    {
        Some(c) => Ok(Json(c)),
        None => Err((StatusCode::NOT_FOUND, "conversation not found".into())),
    }
}

async fn handle_delete_conversation(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    let ok = state.storage.delete_conversation(&id).map_err(internal_err)?;
    Ok(if ok { StatusCode::NO_CONTENT } else { StatusCode::NOT_FOUND })
}

async fn handle_list_messages(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<MessageRecord>>, (StatusCode, String)> {
    state.storage.list_messages(&id).map(Json).map_err(internal_err)
}

async fn handle_get_transcript(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
    Query(q): Query<TranscriptQuery>,
) -> Result<Json<Vec<TranscriptEntry>>, (StatusCode, String)> {
    state
        .storage
        .read_transcript(&id, q.full)
        .map(Json)
        .map_err(internal_err)
}

async fn handle_compact_conversation(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    match state
        .storage
        .compact_conversation(&id)
        .map_err(internal_err)?
    {
        Some(msg) => Ok(Json(serde_json::json!({ "compacted": true, "message": msg }))),
        None => Ok(Json(serde_json::json!({
            "compacted": false,
            "reason": "Need more than 2 uncompacted messages to compact."
        }))),
    }
}

async fn handle_fork_conversation(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<Conversation>), (StatusCode, String)> {
    match state.storage.fork_conversation(&id).map_err(internal_err)? {
        Some(c) => Ok((StatusCode::CREATED, Json(c))),
        None => Err((StatusCode::NOT_FOUND, "conversation not found".into())),
    }
}

// --- L2 Artifacts ---

async fn handle_list_artifacts(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<ArtifactRecord>>, (StatusCode, String)> {
    state.storage.list_artifacts(&id).map(Json).map_err(internal_err)
}

async fn handle_create_artifact(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<CreateArtifactReq>,
) -> Result<(StatusCode, Json<ArtifactRecord>), (StatusCode, String)> {
    let art = state
        .storage
        .create_artifact(
            &req.conv_id,
            &req.title,
            &req.kind,
            &req.content,
            req.request_feedback,
        )
        .map_err(internal_err)?;
    Ok((StatusCode::CREATED, Json(art)))
}

async fn handle_patch_artifact(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
    Json(req): Json<PatchArtifactReq>,
) -> Result<StatusCode, (StatusCode, String)> {
    let ok = state
        .storage
        .update_artifact_status(&id, &req.status)
        .map_err(internal_err)?;
    Ok(if ok { StatusCode::OK } else { StatusCode::NOT_FOUND })
}

async fn handle_delete_artifact(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    let ok = state.storage.delete_artifact(&id).map_err(internal_err)?;
    Ok(if ok { StatusCode::NO_CONTENT } else { StatusCode::NOT_FOUND })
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
    let session_id = req
        .conv_id
        .clone()
        .or_else(|| req.session_id.clone())
        .unwrap_or_else(|| "default".into());
    let cancel = CancellationToken::new();
    {
        let mut map = state.active_cancels.lock().expect("cancels lock");
        if let Some(prev) = map.insert(session_id.clone(), cancel.clone()) {
            prev.cancel();
        }
    }

    // Persist user message if conv_id provided
    let conv_id_opt = req.conv_id.clone();
    if let Some(ref cid) = conv_id_opt {
        if let Some(last_user) = req.messages.iter().rev().find(|m| m.role == "user") {
            let existing_len = state
                .storage
                .list_messages(cid)
                .map(|v| v.len())
                .unwrap_or(0);
            let est_in = (last_user.content.len() as u64 / 4).max(1);
            let _ = state.storage.add_message(
                cid,
                "user",
                &last_user.content,
                None,
                &req.attachments,
                est_in,
                0,
                0.0,
            );
            let title_patch = if existing_len == 0 {
                Some(auto_title(&last_user.content))
            } else {
                None
            };
            let _ = state.storage.update_conversation(
                cid,
                ConversationPatch {
                    title: title_patch,
                    provider_id: Some(req.provider_id.as_str().into()),
                    model_id: Some(req.model.clone()),
                    effort: Some(req.effort.as_str().into()),
                    run_state: Some("running".into()),
                    ..Default::default()
                },
            );
        }
    }

    let (sse_tx, sse_rx) = mpsc::channel::<Result<Event, Infallible>>(128);
    let state_bg = state.clone();

    tokio::spawn(async move {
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
            if let Some(ref cid) = conv_id_opt {
                let _ = state_bg.storage.update_conversation(
                    cid,
                    ConversationPatch {
                        run_state: Some("idle".into()),
                        ..Default::default()
                    },
                );
            }
            return;
        }

        // Build uncompacted history from storage if conv_id is set
        let mut sanitized_msgs: Vec<ChatMessage> = if let Some(ref cid) = conv_id_opt {
            state_bg
                .storage
                .list_messages(cid)
                .unwrap_or_default()
                .into_iter()
                .filter(|m| !m.compacted)
                .map(|m| ChatMessage {
                    role: m.role,
                    content: m.content,
                    thought: None,
                })
                .collect()
        } else {
            req.messages.clone()
        };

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
                    let cfg_opt = state_bg
                        .providers
                        .lock()
                        .expect("providers lock")
                        .iter()
                        .find(|c| &c.id == fb)
                        .cloned();
                    let Some(cfg) = cfg_opt else { continue };
                    if !cfg.enabled {
                        continue;
                    }
                    let fb_model = if cfg.id.is_local() {
                        match probe_ollama_models(&state_bg.http, &cfg.base_url).await {
                            Some(live) if !live.is_empty() => live[0].clone(),
                            _ => continue,
                        }
                    } else {
                        let has_key = state_bg
                            .vault
                            .get(&vault_key_name(fb))
                            .ok()
                            .flatten()
                            .is_some();
                        if !has_key {
                            continue;
                        }
                        if fb == &ProviderId::Openrouter {
                            "openrouter/free".to_string()
                        } else if !cfg.discovered_models.is_empty() {
                            cfg.discovered_models[0].clone()
                        } else {
                            pricing::suggested_models(fb.as_str())
                                .first()
                                .copied()
                                .unwrap_or("default")
                                .to_string()
                        }
                    };
                    candidates.push((fb.clone(), fb_model));
                }
            }
        }

        let mut full_text = String::new();
        let mut full_thought = String::new();
        let mut final_in = 0u64;
        let mut final_out = 0u64;
        let mut final_cost = 0.0;
        let mut last_error: Option<(String, String)> = None;
        let mut emitted_any = false;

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
            if idx > 0 {
                let _ = sse_tx
                    .send(Ok(Event::default().event("fallback").data(
                        serde_json::json!({ "provider_id": pid.as_str(), "model": model_name })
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
                        full_thought.push_str(&delta);
                        let _ = sse_tx
                            .send(Ok(Event::default()
                                .event("thought")
                                .data(serde_json::json!({ "delta": delta }).to_string())))
                            .await;
                    }
                    UnifiedStreamEvent::TextDelta { delta } => {
                        emitted_text = true;
                        emitted_any = true;
                        full_text.push_str(&delta);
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
                        final_in = input_tokens;
                        final_out = output_tokens;
                        final_cost = estimated_cost_usd;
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
                        last_error = Some((code.clone(), message.clone()));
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
                last_error = None;
                break;
            }
        }
        if !emitted_any {
            if let Some((code, message)) = last_error {
                let _ = sse_tx
                    .send(Ok(Event::default().event("error").data(
                        serde_json::json!({ "code": code, "message": message }).to_string(),
                    )))
                    .await;
            }
        }

        if let Some(ref cid) = conv_id_opt {
            if !full_text.is_empty() || !full_thought.is_empty() {
                let thought_opt = if full_thought.is_empty() {
                    None
                } else {
                    Some(full_thought.as_str())
                };
                let _ = state_bg.storage.add_message(
                    cid,
                    "assistant",
                    &full_text,
                    thought_opt,
                    &[],
                    final_in,
                    final_out,
                    final_cost,
                );
            }
            let _ = state_bg.storage.update_conversation(
                cid,
                ConversationPatch {
                    run_state: Some("idle".into()),
                    ..Default::default()
                },
            );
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
    let mut csv =
        String::from("timestamp,provider_id,model,input_tokens,output_tokens,estimated_cost_usd\n");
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
    let seed_scope = paths.config_dir.join("scope.json");
    let storage = Arc::new(CrenelStorage::open_with_engagements(
        &paths.data_dir,
        Some(&seed_scope),
    )?);
    let audit = Arc::new(AuditLog::open(&paths.data_dir));
    let scheduler = Arc::new(SchedulerStore::open(&paths.config_dir));
    let active_scope_path = storage
        .active_engagement_dir()
        .map(|d| d.join("scope.json"))
        .filter(|p| p.exists())
        .unwrap_or_else(|| seed_scope.clone());
    let scope = Arc::new(Mutex::new(ScopePolicy::load(&active_scope_path)));
    let fabric_url = std::env::var("CRENEL_FABRIC_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:47822".into());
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
        storage,
        audit,
        scheduler,
        scope,
        fabric_url,
        policy_rules: Arc::new(Mutex::new(default_rules())),
        approvals: Arc::new(Mutex::new(Vec::new())),
        subagents: Arc::new(Mutex::new(Vec::new())),
        tasks: Arc::new(Mutex::new(Vec::new())),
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
        let tmp = std::env::temp_dir().join(format!("creneld-l2-test-{}", rand::random::<u64>()));
        let paths = CrenelPaths::from_root(&tmp);
        paths.ensure_dirs().unwrap();
        let vault = Arc::new(SecretVault::open(&paths.config_dir).unwrap());
        let storage = Arc::new(CrenelStorage::open_in_memory(paths.data_dir.join("conversations")).unwrap());
        let audit = Arc::new(AuditLog::open(&paths.data_dir));
        let scheduler = Arc::new(SchedulerStore::open(&paths.config_dir));
        let scope = Arc::new(Mutex::new(ScopePolicy::default()));
        let providers = Arc::new(Mutex::new(load_or_default_providers(&paths, &vault)));
        Arc::new(DaemonState {
            usage_path: paths.data_dir.join("usage.jsonl"),
            paths,
            vault,
            storage,
            audit,
            scheduler,
            scope,
            fabric_url: "http://127.0.0.1:47822".into(),
            policy_rules: Arc::new(Mutex::new(default_rules())),
            approvals: Arc::new(Mutex::new(Vec::new())),
            subagents: Arc::new(Mutex::new(Vec::new())),
            tasks: Arc::new(Mutex::new(Vec::new())),
            http: reqwest::Client::new(),
            csrf_token: "test-csrf".into(),
            settings: Arc::new(Mutex::new(AppSettings::default())),
            providers,
            active_cancels: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    #[tokio::test]
    async fn health_projects_conversations_and_artifacts() {
        let state = test_state();
        let app = build_router(state.clone());

        let c_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/conversations")
                    .header("content-type", "application/json")
                    .header("x-crenel-csrf-token", "test-csrf")
                    .body(Body::from(r#"{"title":"L2 Thread"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(c_resp.status(), StatusCode::CREATED);
        let bytes = axum::body::to_bytes(c_resp.into_body(), 1024 * 64).await.unwrap();
        let conv: Conversation = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(conv.title, "L2 Thread");

        let art_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/artifacts")
                    .header("content-type", "application/json")
                    .header("x-crenel-csrf-token", "test-csrf")
                    .body(Body::from(format!(
                        r#"{{"conv_id":"{}","title":"Spec","kind":"markdown","content":"hello"}}"#,
                        conv.id
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(art_resp.status(), StatusCode::CREATED);

        let _ = fs::remove_dir_all(state.paths.config_dir.parent().unwrap());
    }

    #[tokio::test]
    async fn csrf_is_enforced_by_default_and_blocks_missing_token() {
        let state = test_state();
        let app = build_router(state.clone());

        let missing = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/conversations")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"title":"Blocked"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::FORBIDDEN);

        let wrong = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/conversations")
                    .header("content-type", "application/json")
                    .header("x-crenel-csrf-token", "wrong-token")
                    .body(Body::from(r#"{"title":"Blocked"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(wrong.status(), StatusCode::FORBIDDEN);

        let _ = fs::remove_dir_all(state.paths.config_dir.parent().unwrap());
    }

    #[tokio::test]
    async fn self_security_regression_suite() {
        // 1. Scope blocks spoofed wildcard domains, excluded paths, and intrusive tiers
        let mut scope = ScopePolicy::default();
        scope.allowed_domains = vec!["*.example.com".into()];
        scope.allowed_cidrs = vec![];
        assert!(!scope.check_target("https://evil-example.com/", None).allowed);
        assert!(!scope.check_target("https://api.example.com/payments/live-charge", None).allowed);
        assert!(!scope.check_target("https://api.example.com/ok", Some(crenel_scope::RiskTier::ExploitVerify)).allowed);

        // 2. Policy engine enforces strict Deny > Ask > Allow
        let rules = vec![
            PermissionRule::new(crenel_policy::RuleEffect::Allow, "command(rm)"),
            PermissionRule::new(crenel_policy::RuleEffect::Deny, "command(rm -rf)"),
        ];
        assert_eq!(
            crenel_policy::evaluate(&rules, "command", "rm -rf /").decision,
            crenel_policy::PolicyDecision::Deny
        );

        // 3. DLP redacts cloud API keys and JWTs
        let dlp = crenel_dlp::redact("key=sk-proj-1234567890abcdefghijklmnop");
        assert!(!dlp.redacted_text.contains("sk-proj-"));
        assert!(dlp.total_redactions >= 1);

        // 4. Audit chain detects historical tampering
        let tmp = std::env::temp_dir().join(format!("crenel-selfsec-{}", rand::random::<u64>()));
        let audit = AuditLog::open(&tmp);
        audit.append("user", "evt1", &serde_json::json!({"ok": true})).unwrap();
        assert!(audit.verify_chain().valid);
        let log_path = tmp.join("audit.log.jsonl");
        let tampered = fs::read_to_string(&log_path).unwrap().replace("true", "false");
        fs::write(&log_path, tampered).unwrap();
        assert!(!audit.verify_chain().valid);
        let _ = fs::remove_dir_all(&tmp);

        // 5. Cron scheduler always forces disabled on creation
        let stmp = std::env::temp_dir().join(format!("crenel-selfsec-sched-{}", rand::random::<u64>()));
        let sched = SchedulerStore::open(&stmp);
        let auto = sched.create("Test", "CRON_TZ=UTC 0 * * * *", "echo hi", false).unwrap();
        assert!(!auto.enabled);
        let _ = fs::remove_dir_all(&stmp);

        // 6. creneld rejects file:// and out-of-scope URLs on browser launch & repeater
        let state = test_state();
        let app = build_router(state.clone());
        let r_file = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/s2/browser/launch")
                    .header("content-type", "application/json")
                    .header("x-crenel-csrf-token", "test-csrf")
                    .body(Body::from(r#"{"url":"file:///etc/passwd"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_file.status(), StatusCode::BAD_REQUEST);

        let r_oos = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/s2/repeater/send")
                    .header("content-type", "application/json")
                    .header("x-crenel-csrf-token", "test-csrf")
                    .body(Body::from(r#"{"scheme":"https","host":"evil.example.com","raw_request":"GET / HTTP/1.1\r\nHost: evil.example.com\r\n\r\n"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_oos.status(), StatusCode::FORBIDDEN);
        let _ = fs::remove_dir_all(state.paths.config_dir.parent().unwrap());
    }
}
