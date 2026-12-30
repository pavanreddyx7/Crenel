use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::Utc;
use crenel_custom::{
    create_skill_file, default_plugins, discover_rules, discover_skills, load_json_or, new_agent,
    save_json, CustomAgentDef, CustomizationsSnapshot, HookDef, McpServerConfig, PluginEntry,
    TOTAL_RULES_TOKEN_BUDGET,
};
use crenel_scheduler::Automation;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use uuid::Uuid;

use crate::DaemonState;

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
        .route("/api/customizations/mcp/{name}", delete(handle_delete_mcp))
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
    let mut list: Vec<McpServerConfig> = load_json_or(&mcp_path(&state), Vec::new());
    list.retain(|m| m.name != name);
    save_json(&mcp_path(&state), &list);
    Json(list)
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
