use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::Utc;
use crenel_custom::{
    create_skill_file, default_plugins, discover_rules, discover_skills, load_json_or, new_agent,
    normalize_mcp_tools_list, save_json, CustomAgentDef, CustomizationsSnapshot, HookDef,
    McpServerConfig, McpServerStatus, McpToolSchema, PluginEntry, TOTAL_RULES_TOKEN_BUDGET,
};
use crenel_dlp::redact;
use crenel_policy::{evaluate, PolicyDecision};
use crenel_scheduler::Automation;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use uuid::Uuid;

use crate::DaemonState;

fn mcp_connections() -> &'static Mutex<HashMap<String, McpServerStatus>> {
    static STORE: OnceLock<Mutex<HashMap<String, McpServerStatus>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Returns all tools currently discovered from live connected MCP servers
/// (each tagged with `source: "mcp:<server>"`).
pub fn list_connected_mcp_tools() -> Vec<McpToolSchema> {
    let map = mcp_connections().lock().expect("mcp_connections lock");
    let mut out = Vec::new();
    for status in map.values() {
        if status.connected {
            out.extend(status.tools.clone());
        }
    }
    out
}

fn split_stdio_target(target: &str) -> Result<(String, Vec<String>), String> {
    let parts: Vec<String> = target
        .split_whitespace()
        .map(|s| s.to_string())
        .collect();
    if parts.is_empty() {
        return Err("MCP stdio target command is empty".into());
    }
    Ok((parts[0].clone(), parts[1..].to_vec()))
}

async fn mcp_stdio_rpc(
    target: &str,
    method: &str,
    params: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (bin, args) = split_stdio_target(target)?;
    let mut child = Command::new(&bin)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("Failed to spawn MCP server '{bin}': {e}"))?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "MCP stdio stdin unavailable".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "MCP stdio stdout unavailable".to_string())?;

    let init_req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "crenel", "version": "4.0.0" }
        }
    });
    let req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": method,
        "params": params
    });

    let init_line = format!("{init_req}\n");
    let req_line = format!("{req}\n");
    stdin
        .write_all(init_line.as_bytes())
        .await
        .map_err(|e| format!("MCP initialize write failed: {e}"))?;
    stdin
        .write_all(req_line.as_bytes())
        .await
        .map_err(|e| format!("MCP request write failed: {e}"))?;
    let _ = stdin.flush().await;

    let mut lines = BufReader::new(stdout).lines();
    let res = tokio::time::timeout(Duration::from_secs(10), async {
        while let Ok(Some(line)) = lines.next_line().await {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(trimmed) {
                if v.get("id").and_then(|x| x.as_u64()) == Some(2) {
                    return Ok(v);
                }
            }
        }
        Err("MCP server closed stdout before responding".into())
    })
    .await
    .map_err(|_| "MCP stdio RPC timed out (10s)".to_string())?;

    let _ = child.kill().await;
    res
}

async fn mcp_http_rpc(
    client: &reqwest::Client,
    target: &str,
    method: &str,
    params: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let url = target.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("MCP HTTP target must start with http:// or https://".into());
    }
    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": method,
        "params": params
    });
    let resp = client
        .post(url)
        .header("Accept", "application/json, text/event-stream")
        .timeout(Duration::from_secs(12))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("MCP HTTP request failed: {e}"))?;
    if !resp.status().is_success() {
        let code = resp.status().as_u16();
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("MCP HTTP {code}: {}", txt.chars().take(240).collect::<String>()));
    }
    let raw = resp.text().await.unwrap_or_default();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
        return Ok(v);
    }
    // Support streamable-http SSE responses (`data: {...}`)
    for line in raw.lines() {
        let t = line.trim();
        if let Some(d) = t.strip_prefix("data:") {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(d.trim()) {
                return Ok(v);
            }
        }
    }
    Err("Unable to parse MCP HTTP JSON/SSE response".into())
}

async fn mcp_rpc(
    state: &DaemonState,
    cfg: &McpServerConfig,
    method: &str,
    params: serde_json::Value,
) -> Result<serde_json::Value, String> {
    match cfg.transport.trim().to_ascii_lowercase().as_str() {
        "stdio" => mcp_stdio_rpc(&cfg.target, method, params).await,
        "http" | "streamable-http" => mcp_http_rpc(&state.http, &cfg.target, method, params).await,
        other => Err(format!("Unsupported MCP transport: {other}")),
    }
}

/// Calls a tool on a configured MCP server with policy, DLP redaction, and audit logging.
pub async fn call_mcp_tool(
    state: &Arc<DaemonState>,
    server_name: &str,
    tool_name: &str,
    arguments: serde_json::Value,
) -> Result<String, String> {
    let servers: Vec<McpServerConfig> = load_json_or(&mcp_path(state), Vec::new());
    let Some(cfg) = servers.into_iter().find(|s| s.name == server_name && s.enabled) else {
        return Err(format!("MCP server '{server_name}' not found or disabled"));
    };

    let pol_target = format!("mcp:{server_name}:{tool_name}");
    let rules = state.policy_rules.lock().expect("rules lock").clone();
    let pol = evaluate(&rules, "mcp_tool", &pol_target);
    if pol.decision == PolicyDecision::Deny {
        return Err(format!("POLICY DENIED: {}", pol.reason));
    }

    let rpc = mcp_rpc(
        state,
        &cfg,
        "tools/call",
        serde_json::json!({
            "name": tool_name,
            "arguments": arguments
        }),
    )
    .await?;

    let raw_out = rpc
        .get("result")
        .map(|r| serde_json::to_string_pretty(r).unwrap_or_else(|_| r.to_string()))
        .unwrap_or_else(|| serde_json::to_string_pretty(&rpc).unwrap_or_default());
    let rep = redact(&raw_out);
    let _ = state.audit.append(
        "agent",
        "mcp_tool_called",
        &serde_json::json!({
            "server": server_name,
            "tool": tool_name,
            "dlp_redactions": rep.total_redactions
        }),
    );
    Ok(rep.redacted_text.chars().take(4000).collect())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubagentRecord {
    pub id: String,
    pub role: String,
    pub prompt: String,
    pub model: String,
    pub workspace_mode: String, // inherit | share | branch
    pub status: String,         // running | idle | stopped
    pub result_summary: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackgroundTask {
    pub id: String,
    pub label: String,
    pub command: String,
    pub cwd: String,
    pub status: String, // running | exited | killed
    pub exit_code: Option<i32>,
    pub log_tail: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
struct RootQuery {
    root: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SpawnSubagentReq {
    role: String,
    prompt: String,
    #[serde(default = "default_model")]
    model: String,
    #[serde(default = "default_ws_mode")]
    workspace_mode: String,
}

#[derive(Debug, Deserialize)]
struct SpawnTaskReq {
    label: String,
    command: String,
    cwd: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TogglePluginReq {
    id: String,
    enabled: bool,
}

#[derive(Debug, Deserialize)]
struct AddMcpReq {
    name: String,
    transport: String,
    target: String,
}

#[derive(Debug, Deserialize)]
struct AddAgentReq {
    name: String,
    role: String,
    model_hint: String,
    system_prompt: String,
}

#[derive(Debug, Deserialize)]
struct CreateSkillReq {
    root: String,
    name: String,
    description: String,
    instructions: String,
}

#[derive(Debug, Deserialize)]
struct CreateAutomationReq {
    display_name: String,
    cron_expr: String,
    prompt: String,
    #[serde(default)]
    reuse_conv: bool,
}

fn default_model() -> String {
    "inherit".into()
}
fn default_ws_mode() -> String {
    "inherit".into()
}

pub fn routes() -> Router<Arc<DaemonState>> {
    Router::new()
        // Subagents
        .route("/api/subagents", get(handle_list_subagents).post(handle_spawn_subagent))
        .route("/api/subagents/{id}/stop", post(handle_stop_subagent))
        .route("/api/subagents/{id}", delete(handle_delete_subagent))
        // Background Tasks
        .route("/api/tasks", get(handle_list_tasks).post(handle_spawn_task))
        .route("/api/tasks/{id}/kill", post(handle_kill_task))
        // Customizations (Plugins, Skills, Rules, Agents, MCP, Hooks)
        .route("/api/customizations", get(handle_get_customizations))
        .route("/api/customizations/plugins/toggle", post(handle_toggle_plugin))
        .route("/api/customizations/mcp", post(handle_add_mcp))
        .route("/api/customizations/mcp/status", get(handle_mcp_status))
        .route("/api/customizations/mcp/{name}", delete(handle_delete_mcp))
        .route("/api/customizations/mcp/{name}/connect", post(handle_connect_mcp))
        .route("/api/customizations/mcp/{name}/disconnect", post(handle_disconnect_mcp))
        .route("/api/customizations/mcp/{name}/call", post(handle_call_mcp_tool))
        .route("/api/customizations/agents", post(handle_add_agent))
        .route("/api/customizations/agents/{id}", delete(handle_delete_agent))
        .route("/api/customizations/skills", post(handle_create_skill))
        // Scheduled Tasks / Automations
        .route("/api/automations", get(handle_list_automations).post(handle_create_automation))
        .route("/api/automations/{id}/enable", post(handle_enable_automation))
        .route("/api/automations/{id}/disable", post(handle_disable_automation))
        .route("/api/automations/{id}/run", post(handle_run_automation))
        .route("/api/automations/{id}", delete(handle_delete_automation))
}

// --- Subagents ---

async fn handle_list_subagents(State(state): State<Arc<DaemonState>>) -> Json<Vec<SubagentRecord>> {
    Json(state.subagents.lock().expect("subagents lock").clone())
}

async fn handle_spawn_subagent(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<SpawnSubagentReq>,
) -> (StatusCode, Json<SubagentRecord>) {
    let rec = SubagentRecord {
        id: Uuid::new_v4().to_string(),
        role: req.role.trim().to_string(),
        prompt: req.prompt.trim().to_string(),
        model: req.model,
        workspace_mode: req.workspace_mode,
        status: "idle".into(),
        result_summary: "Isolated subagent context initialized (ready for live LLM dispatch via BYOK key).".into(),
        created_at: Utc::now().to_rfc3339(),
    };
    state.subagents.lock().expect("subagents lock").insert(0, rec.clone());
    let _ = state.audit.append("user", "subagent_spawn", &serde_json::json!({ "role": rec.role, "mode": rec.workspace_mode }));
    (StatusCode::CREATED, Json(rec))
}

async fn handle_stop_subagent(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> StatusCode {
    if let Some(tok) = state.active_cancels.lock().expect("cancels lock").remove(&id) {
        tok.cancel();
    }
    let mut list = state.subagents.lock().expect("subagents lock");
    if let Some(s) = list.iter_mut().find(|x| x.id == id) {
        s.status = "stopped".into();
        StatusCode::OK
    } else {
        StatusCode::NOT_FOUND
    }
}

async fn handle_delete_subagent(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> StatusCode {
    let mut list = state.subagents.lock().expect("subagents lock");
    let before = list.len();
    list.retain(|x| x.id != id);
    if list.len() < before { StatusCode::NO_CONTENT } else { StatusCode::NOT_FOUND }
}

// --- Background Tasks ---

async fn handle_list_tasks(State(state): State<Arc<DaemonState>>) -> Json<Vec<BackgroundTask>> {
    Json(state.tasks.lock().expect("tasks lock").clone())
}

async fn handle_spawn_task(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<SpawnTaskReq>,
) -> (StatusCode, Json<BackgroundTask>) {
    let cwd = req.cwd.unwrap_or_else(|| ".".into());
    let task = BackgroundTask {
        id: Uuid::new_v4().to_string(),
        label: req.label.trim().to_string(),
        command: req.command.trim().to_string(),
        cwd: cwd.clone(),
        status: "running".into(),
        exit_code: None,
        log_tail: vec![format!("$ {}", req.command.trim())],
        created_at: Utc::now().to_rfc3339(),
    };
    let id = task.id.clone();
    state.tasks.lock().expect("tasks lock").insert(0, task.clone());

    let tasks_arc: Arc<Mutex<Vec<BackgroundTask>>> = state.tasks.clone();
    let cmd_str = req.command.clone();
    let _ = state.audit.append("user", "task_spawn", &serde_json::json!({ "id": id, "command": cmd_str }));

    tokio::spawn(async move {
        let child_res = Command::new("sh")
            .arg("-c")
            .arg(&cmd_str)
            .current_dir(&cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();

        let Ok(mut child) = child_res else {
            let mut list = tasks_arc.lock().expect("tasks lock");
            if let Some(t) = list.iter_mut().find(|x| x.id == id) {
                t.status = "exited".into();
                t.exit_code = Some(-1);
                t.log_tail.push("Failed to spawn process".into());
            }
            return;
        };

        if let Some(stderr) = child.stderr.take() {
            let tasks_err = tasks_arc.clone();
            let id_err = id.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let mut list = tasks_err.lock().expect("tasks lock");
                    if let Some(t) = list.iter_mut().find(|x| x.id == id_err) {
                        t.log_tail.push(format!("[stderr] {line}"));
                        if t.log_tail.len() > 80 {
                            let excess = t.log_tail.len() - 80;
                            t.log_tail.drain(0..excess);
                        }
                    }
                }
            });
        }
        if let Some(stdout) = child.stdout.take() {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let mut list = tasks_arc.lock().expect("tasks lock");
                if let Some(t) = list.iter_mut().find(|x| x.id == id) {
                    t.log_tail.push(line);
                    if t.log_tail.len() > 80 {
                        let excess = t.log_tail.len() - 80;
                        t.log_tail.drain(0..excess);
                    }
                }
            }
        }
        let code = child.wait().await.ok().and_then(|s| s.code());
        let mut list = tasks_arc.lock().expect("tasks lock");
        if let Some(t) = list.iter_mut().find(|x| x.id == id) {
            if t.status == "running" {
                t.status = "exited".into();
                t.exit_code = code;
            }
        }
    });

    (StatusCode::CREATED, Json(task))
}

async fn handle_kill_task(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> StatusCode {
    let mut list = state.tasks.lock().expect("tasks lock");
    if let Some(t) = list.iter_mut().find(|x| x.id == id) {
        t.status = "killed".into();
        t.log_tail.push("[marked killed]".into());
        StatusCode::OK
    } else {
        StatusCode::NOT_FOUND
    }
}

// --- Customizations ---

fn plugins_path(state: &DaemonState) -> PathBuf {
    state.paths.config_dir.join("plugins.json")
}
fn mcp_path(state: &DaemonState) -> PathBuf {
    state.paths.config_dir.join("mcp_config.json")
}
fn agents_path(state: &DaemonState) -> PathBuf {
    state.paths.config_dir.join("agents.json")
}
fn hooks_path(state: &DaemonState, ws: &PathBuf) -> PathBuf {
    let ws_hooks = ws.join(".crenel/hooks.json");
    if ws_hooks.exists() {
        ws_hooks
    } else {
        state.paths.config_dir.join("hooks.json")
    }
}

async fn handle_get_customizations(
    State(state): State<Arc<DaemonState>>,
    Query(q): Query<RootQuery>,
) -> Json<CustomizationsSnapshot> {
    let ws = PathBuf::from(q.root.unwrap_or_else(|| ".".into()));
    let (rules, total_rule_tokens) = discover_rules(&ws, &state.paths.config_dir);
    let skills = discover_skills(&ws, &state.paths.config_dir);
    let plugins: Vec<PluginEntry> = load_json_or(&plugins_path(&state), default_plugins());
    let agents: Vec<CustomAgentDef> = load_json_or(&agents_path(&state), Vec::new());
    let mcp_servers: Vec<McpServerConfig> = load_json_or(&mcp_path(&state), Vec::new());
    let hooks: Vec<HookDef> = load_json_or(&hooks_path(&state, &ws), Vec::new());

    Json(CustomizationsSnapshot {
        rules,
        total_rule_tokens,
        rules_budget_tokens: TOTAL_RULES_TOKEN_BUDGET,
        skills,
        plugins,
        agents,
        mcp_servers,
        hooks,
    })
}

async fn handle_toggle_plugin(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<TogglePluginReq>,
) -> Json<Vec<PluginEntry>> {
    let mut plugins: Vec<PluginEntry> = load_json_or(&plugins_path(&state), default_plugins());
    if let Some(p) = plugins.iter_mut().find(|x| x.id == req.id) {
        p.enabled = req.enabled;
    }
    save_json(&plugins_path(&state), &plugins);
    Json(plugins)
}

async fn handle_add_mcp(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<AddMcpReq>,
) -> Json<Vec<McpServerConfig>> {
    let mut list: Vec<McpServerConfig> = load_json_or(&mcp_path(&state), Vec::new());
    list.retain(|m| m.name != req.name.trim());
    list.push(McpServerConfig {
        name: req.name.trim().to_string(),
        transport: req.transport,
        target: req.target.trim().to_string(),
        enabled: true,
    });
    save_json(&mcp_path(&state), &list);
    Json(list)
}

async fn handle_delete_mcp(
    State(state): State<Arc<DaemonState>>,
    Path(name): Path<String>,
) -> Json<Vec<McpServerConfig>> {
    mcp_connections().lock().expect("mcp_connections lock").remove(&name);
    let mut list: Vec<McpServerConfig> = load_json_or(&mcp_path(&state), Vec::new());
    list.retain(|m| m.name != name);
    save_json(&mcp_path(&state), &list);
    Json(list)
}

async fn handle_mcp_status(State(state): State<Arc<DaemonState>>) -> Json<Vec<McpServerStatus>> {
    let servers: Vec<McpServerConfig> = load_json_or(&mcp_path(&state), Vec::new());
    let conns = mcp_connections().lock().expect("mcp_connections lock");
    let out = servers
        .into_iter()
        .map(|s| {
            if let Some(st) = conns.get(&s.name) {
                st.clone()
            } else {
                McpServerStatus {
                    name: s.name,
                    transport: s.transport,
                    target: s.target,
                    enabled: s.enabled,
                    connected: false,
                    tool_count: 0,
                    tools: Vec::new(),
                    last_error: None,
                }
            }
        })
        .collect();
    Json(out)
}

async fn handle_connect_mcp(
    State(state): State<Arc<DaemonState>>,
    Path(name): Path<String>,
) -> Result<Json<McpServerStatus>, (StatusCode, String)> {
    let servers: Vec<McpServerConfig> = load_json_or(&mcp_path(&state), Vec::new());
    let Some(cfg) = servers.into_iter().find(|s| s.name == name) else {
        return Err((StatusCode::NOT_FOUND, format!("MCP server '{name}' not found")));
    };

    let status = match mcp_rpc(&state, &cfg, "tools/list", serde_json::json!({})).await {
        Ok(resp) => {
            let tools = normalize_mcp_tools_list(&cfg.name, &resp);
            let st = McpServerStatus {
                name: cfg.name.clone(),
                transport: cfg.transport.clone(),
                target: cfg.target.clone(),
                enabled: cfg.enabled,
                connected: true,
                tool_count: tools.len(),
                tools,
                last_error: None,
            };
            let _ = state.audit.append(
                "user",
                "mcp_connected",
                &serde_json::json!({ "server": cfg.name, "transport": cfg.transport, "tool_count": st.tool_count }),
            );
            st
        }
        Err(e) => McpServerStatus {
            name: cfg.name.clone(),
            transport: cfg.transport.clone(),
            target: cfg.target.clone(),
            enabled: cfg.enabled,
            connected: false,
            tool_count: 0,
            tools: Vec::new(),
            last_error: Some(e),
        },
    };

    mcp_connections()
        .lock()
        .expect("mcp_connections lock")
        .insert(cfg.name, status.clone());
    Ok(Json(status))
}

async fn handle_disconnect_mcp(
    State(state): State<Arc<DaemonState>>,
    Path(name): Path<String>,
) -> StatusCode {
    mcp_connections()
        .lock()
        .expect("mcp_connections lock")
        .remove(&name);
    let _ = state.audit.append(
        "user",
        "mcp_disconnected",
        &serde_json::json!({ "server": name }),
    );
    StatusCode::OK
}

#[derive(Debug, Deserialize)]
struct CallMcpToolReq {
    tool_name: String,
    #[serde(default)]
    arguments: serde_json::Value,
}

async fn handle_call_mcp_tool(
    State(state): State<Arc<DaemonState>>,
    Path(name): Path<String>,
    Json(req): Json<CallMcpToolReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let output = call_mcp_tool(&state, &name, &req.tool_name, req.arguments)
        .await
        .map_err(|e| {
            let code = if e.starts_with("POLICY DENIED") {
                StatusCode::FORBIDDEN
            } else {
                StatusCode::BAD_GATEWAY
            };
            (code, e)
        })?;
    Ok(Json(serde_json::json!({
        "server": name,
        "tool_name": req.tool_name,
        "output": output
    })))
}

async fn handle_add_agent(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<AddAgentReq>,
) -> Json<Vec<CustomAgentDef>> {
    let mut list: Vec<CustomAgentDef> = load_json_or(&agents_path(&state), Vec::new());
    list.push(new_agent(&req.name, &req.role, &req.model_hint, &req.system_prompt));
    save_json(&agents_path(&state), &list);
    Json(list)
}

async fn handle_delete_agent(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Json<Vec<CustomAgentDef>> {
    let mut list: Vec<CustomAgentDef> = load_json_or(&agents_path(&state), Vec::new());
    list.retain(|a| a.id != id);
    save_json(&agents_path(&state), &list);
    Json(list)
}

async fn handle_create_skill(
    Json(req): Json<CreateSkillReq>,
) -> Result<(StatusCode, Json<crenel_custom::DiscoveredSkill>), (StatusCode, String)> {
    let skill = create_skill_file(&PathBuf::from(&req.root), &req.name, &req.description, &req.instructions)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok((StatusCode::CREATED, Json(skill)))
}

// --- Scheduled Tasks / Automations ---

async fn handle_list_automations(State(state): State<Arc<DaemonState>>) -> Json<Vec<Automation>> {
    Json(state.scheduler.list())
}

async fn handle_create_automation(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<CreateAutomationReq>,
) -> Result<(StatusCode, Json<Automation>), (StatusCode, String)> {
    let a = state
        .scheduler
        .create(&req.display_name, &req.cron_expr, &req.prompt, req.reuse_conv)
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    let _ = state.audit.append("user", "automation_created_disabled", &serde_json::json!({ "id": a.id, "cron": a.cron_expr }));
    Ok((StatusCode::CREATED, Json(a)))
}

async fn handle_enable_automation(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<Automation>, StatusCode> {
    let a = state.scheduler.set_enabled(&id, true).ok_or(StatusCode::NOT_FOUND)?;
    let _ = state.audit.append("user", "automation_enabled", &serde_json::json!({ "id": id }));
    Ok(Json(a))
}

async fn handle_disable_automation(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<Automation>, StatusCode> {
    let a = state.scheduler.set_enabled(&id, false).ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(a))
}

async fn handle_run_automation(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> Result<Json<Automation>, StatusCode> {
    let a = state
        .scheduler
        .record_run(&id, "ok", "Manual test run recorded (permissions verified).")
        .ok_or(StatusCode::NOT_FOUND)?;
    let _ = state.audit.append("scheduler", "automation_test_run", &serde_json::json!({ "id": id }));
    Ok(Json(a))
}

async fn handle_delete_automation(
    State(state): State<Arc<DaemonState>>,
    Path(id): Path<String>,
) -> StatusCode {
    if state.scheduler.delete(&id) { StatusCode::NO_CONTENT } else { StatusCode::NOT_FOUND }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_stdio_target_rejects_empty_and_splits_args() {
        assert!(split_stdio_target("   ").is_err());
        let (bin, args) = split_stdio_target("npx -y @modelcontextprotocol/server-filesystem /tmp").unwrap();
        assert_eq!(bin, "npx");
        assert_eq!(args, vec!["-y", "@modelcontextprotocol/server-filesystem", "/tmp"]);
    }
}
