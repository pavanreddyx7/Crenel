use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Instant;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use crenel_policy::{
    build_bwrap_args, bwrap_available, evaluate, PermissionRule, PolicyDecision, RuleEffect,
};
use futures_util::{SinkExt, StreamExt};
use ignore::WalkBuilder;
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::DaemonState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingApproval {
    pub id: String,
    pub command: String,
    pub cwd: String,
    pub reason: String,
    pub matched_rule: Option<String>,
    pub sandbox: bool,
    pub status: String, // pending | approved | denied
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
struct TreeEntry {
    path: String,
    name: String,
    is_dir: bool,
    size: u64,
}

#[derive(Debug, Serialize)]
struct GitFileStatus {
    code: String,
    path: String,
}

#[derive(Debug, Deserialize)]
struct RootQuery {
    root: Option<String>,
    #[serde(default)]
    path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct WriteFileReq {
    root: String,
    path: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct RevertReq {
    root: String,
    path: String,
}

#[derive(Debug, Deserialize)]
struct AddRuleReq {
    effect: RuleEffect,
    pattern: String,
}

#[derive(Debug, Deserialize)]
struct ExecReq {
    command: String,
    cwd: Option<String>,
    #[serde(default = "default_true")]
    sandbox: bool,
    #[serde(default)]
    allow_network: bool,
    #[serde(default)]
    bypass_approval: bool,
}

#[derive(Debug, Deserialize)]
struct DecideApprovalReq {
    decision: String, // approve | deny
}

#[derive(Debug, Deserialize)]
struct TermWsQuery {
    cwd: Option<String>,
}

fn default_true() -> bool {
    true
}

fn resolve_root(root: Option<&str>) -> PathBuf {
    let raw = root.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(".");
    PathBuf::from(raw)
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(raw))
}

/// Ensures `rel_path` stays inside `root` (prevents `../` traversal escapes).
fn safe_join(root: &Path, rel_path: &str) -> Result<PathBuf, (StatusCode, String)> {
    let clean = rel_path.trim().trim_start_matches('/');
    if clean.contains("..") {
        return Err((StatusCode::BAD_REQUEST, "path traversal blocked".into()));
    }
    Ok(root.join(clean))
}

pub fn routes() -> Router<Arc<DaemonState>> {
    Router::new()
        // Files
        .route("/api/files/tree", get(handle_files_tree))
        .route("/api/files/read", get(handle_files_read))
        .route("/api/files/write", put(handle_files_write))
        // Git / Review
        .route("/api/git/status", get(handle_git_status))
        .route("/api/git/diff", get(handle_git_diff))
        .route("/api/git/revert", post(handle_git_revert))
        // Policy & Approvals
        .route("/api/policy/rules", get(handle_list_rules).post(handle_add_rule))
        .route("/api/policy/rules/{id}", delete(handle_delete_rule))
        .route("/api/approvals", get(handle_list_approvals))
        .route("/api/approvals/{id}/decide", post(handle_decide_approval))
        // Sandboxed Exec + Interactive PTY WebSocket
        .route("/api/terminal/exec", post(handle_exec))
        .route("/api/terminal/ws", get(handle_terminal_ws))
        // Audit Chain
        .route("/api/audit", get(handle_audit_list))
        .route("/api/audit/verify", get(handle_audit_verify))
}

async fn handle_files_tree(Query(q): Query<RootQuery>) -> Json<serde_json::Value> {
    let root = resolve_root(q.root.as_deref());
    let mut entries = Vec::new();
    let walker = WalkBuilder::new(&root)
        .hidden(false)
        .git_ignore(true)
        .max_depth(Some(5))
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            name != ".git" && name != "node_modules" && name != "target"
        })
        .build();

    for entry in walker.flatten() {
        if entry.path() == root {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(&root)
            .unwrap_or(entry.path())
            .display()
            .to_string();
        let meta = entry.metadata().ok();
        entries.push(TreeEntry {
            name: entry.file_name().to_string_lossy().to_string(),
            is_dir: meta.as_ref().map(|m| m.is_dir()).unwrap_or(false),
            size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
            path: rel,
        });
        if entries.len() >= 400 {
            break;
        }
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Json(serde_json::json!({
        "root": root.display().to_string(),
        "entries": entries,
    }))
}

async fn handle_files_read(
    State(state): State<Arc<DaemonState>>,
    Query(q): Query<RootQuery>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let root = resolve_root(q.root.as_deref());
    let rel = q.path.ok_or((StatusCode::BAD_REQUEST, "missing path".into()))?;
    let rules = state.policy_rules.lock().expect("rules lock").clone();
    let check = evaluate(&rules, "read_file", &rel);
    if check.decision == PolicyDecision::Deny {
        let _ = state.audit.append("user", "policy_deny", &serde_json::json!({ "action": "read_file", "path": rel, "rule": check.matched_rule }));
        return Err((StatusCode::FORBIDDEN, check.reason));
    }
    let full = safe_join(&root, &rel)?;
    let bytes = std::fs::read(&full).map_err(|e| (StatusCode::NOT_FOUND, e.to_string()))?;
    let truncated = bytes.len() > 256 * 1024;
    let slice = if truncated { &bytes[..256 * 1024] } else { &bytes };
    let content = String::from_utf8_lossy(slice).to_string();
    Ok(Json(serde_json::json!({
        "path": rel,
        "content": content,
        "size": bytes.len(),
        "truncated": truncated,
    })))
}

async fn handle_files_write(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<WriteFileReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let root = resolve_root(Some(&req.root));
    let full = safe_join(&root, &req.path)?;
    if let Some(parent) = full.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&full, req.content.as_bytes())
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let _ = state.audit.append(
        "user",
        "file_write",
        &serde_json::json!({ "root": root.display().to_string(), "path": req.path, "bytes": req.content.len() }),
    );
    Ok(Json(serde_json::json!({ "ok": true, "path": req.path })))
}

async fn handle_git_status(Query(q): Query<RootQuery>) -> Json<serde_json::Value> {
    let root = resolve_root(q.root.as_deref());
    let out = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["status", "--porcelain"])
        .output();
    match out {
        Ok(o) if o.status.success() => {
            let files: Vec<GitFileStatus> = String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter(|l| l.len() >= 4)
                .map(|l| GitFileStatus {
                    code: l[..2].trim().to_string(),
                    path: l[3..].trim().to_string(),
                })
                .collect();
            Json(serde_json::json!({ "is_git": true, "root": root.display().to_string(), "files": files }))
        }
        _ => Json(serde_json::json!({ "is_git": false, "root": root.display().to_string(), "files": [] })),
    }
}

async fn handle_git_diff(Query(q): Query<RootQuery>) -> Json<serde_json::Value> {
    let root = resolve_root(q.root.as_deref());
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(&root).arg("diff");
    if let Some(p) = q.path.as_deref().filter(|s| !s.trim().is_empty()) {
        cmd.arg("--").arg(p);
    }
    let diff = cmd
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    Json(serde_json::json!({ "diff": diff }))
}

async fn handle_git_revert(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<RevertReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let root = resolve_root(Some(&req.root));
    let out = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["checkout", "--", &req.path])
        .output()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if !out.status.success() {
        return Err((
            StatusCode::BAD_REQUEST,
            String::from_utf8_lossy(&out.stderr).to_string(),
        ));
    }
    let _ = state.audit.append("user", "git_revert", &serde_json::json!({ "path": req.path }));
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn handle_list_rules(State(state): State<Arc<DaemonState>>) -> Json<Vec<PermissionRule>> {
    Json(state.policy_rules.lock().expect("rules lock").clone())
}

async fn handle_add_rule(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<AddRuleReq>,
) -> (StatusCode, Json<PermissionRule>) {
    let rule = PermissionRule::new(req.effect, req.pattern);
    state.policy_rules.lock().expect("rules lock").push(rule.clone());
    let _ = state.audit.append("user", "policy_rule_add", &serde_json::json!({ "pattern": rule.pattern, "effect": rule.effect }));
    (StatusCode::CREATED, Json(rule))
}

async fn handle_delete_rule(
    State(state): State<Arc<DaemonState>>,
    AxumPath(id): AxumPath<String>,
) -> StatusCode {
    let mut rules = state.policy_rules.lock().expect("rules lock");
    let before = rules.len();
    rules.retain(|r| r.id != id);
    if rules.len() < before {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::NOT_FOUND
    }
}

async fn handle_list_approvals(State(state): State<Arc<DaemonState>>) -> Json<Vec<PendingApproval>> {
    Json(state.approvals.lock().expect("approvals lock").clone())
}

fn run_command_inner(command: &str, cwd: &Path, sandbox: bool, allow_network: bool) -> serde_json::Value {
    let t0 = Instant::now();
    let use_bwrap = sandbox && bwrap_available();
    let out = if use_bwrap {
        let args = build_bwrap_args(cwd, command, allow_network);
        Command::new("bwrap").args(&args).output()
    } else {
        Command::new("sh").arg("-c").arg(command).current_dir(cwd).output()
    };
    let duration_ms = t0.elapsed().as_millis() as u64;
    match out {
        Ok(o) => serde_json::json!({
            "status": if o.status.success() { "ok" } else { "error" },
            "exit_code": o.status.code().unwrap_or(-1),
            "stdout": String::from_utf8_lossy(&o.stdout).to_string(),
            "stderr": String::from_utf8_lossy(&o.stderr).to_string(),
            "sandboxed": use_bwrap,
            "duration_ms": duration_ms,
        }),
        Err(e) => serde_json::json!({
            "status": "error",
            "exit_code": -1,
            "stdout": "",
            "stderr": e.to_string(),
            "sandboxed": use_bwrap,
            "duration_ms": duration_ms,
        }),
    }
}

async fn handle_exec(
    State(state): State<Arc<DaemonState>>,
    Json(req): Json<ExecReq>,
) -> Json<serde_json::Value> {
    let cwd = resolve_root(req.cwd.as_deref());
    let rules = state.policy_rules.lock().expect("rules lock").clone();
    let check = evaluate(&rules, "command", &req.command);

    if check.decision == PolicyDecision::Deny {
        let _ = state.audit.append(
            "user",
            "cmd_denied",
            &serde_json::json!({ "command": req.command, "rule": check.matched_rule }),
        );
        return Json(serde_json::json!({
            "status": "denied",
            "reason": check.reason,
            "matched_rule": check.matched_rule,
        }));
    }

    if check.decision == PolicyDecision::Ask && !req.bypass_approval {
        let appr = PendingApproval {
            id: Uuid::new_v4().to_string(),
            command: req.command.clone(),
            cwd: cwd.display().to_string(),
            reason: check.reason.clone(),
            matched_rule: check.matched_rule.clone(),
            sandbox: req.sandbox,
            status: "pending".into(),
            created_at: chrono::Utc::now().timestamp_millis(),
        };
        state.approvals.lock().expect("approvals lock").insert(0, appr.clone());
        let _ = state.audit.append(
            "user",
            "approval_requested",
            &serde_json::json!({ "id": appr.id, "command": appr.command }),
        );
        return Json(serde_json::json!({
            "status": "approval_required",
            "approval": appr,
        }));
    }

    let result = run_command_inner(&req.command, &cwd, req.sandbox, req.allow_network);
    let _ = state.audit.append(
        "user",
        "cmd_exec",
        &serde_json::json!({
            "command": req.command,
            "cwd": cwd.display().to_string(),
            "sandboxed": result["sandboxed"],
            "exit_code": result["exit_code"],
        }),
    );
    Json(result)
}

async fn handle_decide_approval(
    State(state): State<Arc<DaemonState>>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<DecideApprovalReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let target = {
        let mut list = state.approvals.lock().expect("approvals lock");
        let item = list.iter_mut().find(|a| a.id == id).ok_or(StatusCode::NOT_FOUND)?;
        if req.decision.eq_ignore_ascii_case("approve") {
            item.status = "approved".into();
        } else {
            item.status = "denied".into();
        }
        item.clone()
    };

    if target.status == "approved" {
        let cwd = resolve_root(Some(&target.cwd));
        let res = run_command_inner(&target.command, &cwd, target.sandbox, false);
        let _ = state.audit.append(
            "user",
            "approval_approved",
            &serde_json::json!({ "id": id, "command": target.command, "exit_code": res["exit_code"] }),
        );
        Ok(Json(serde_json::json!({ "approval": target, "exec": res })))
    } else {
        let _ = state.audit.append("user", "approval_denied", &serde_json::json!({ "id": id, "command": target.command }));
        Ok(Json(serde_json::json!({ "approval": target })))
    }
}

async fn handle_audit_list(State(state): State<Arc<DaemonState>>) -> Json<serde_json::Value> {
    let entries = state.audit.list_recent(100);
    let verify = state.audit.verify_chain();
    Json(serde_json::json!({ "verify": verify, "entries": entries }))
}

async fn handle_audit_verify(State(state): State<Arc<DaemonState>>) -> Json<crenel_audit::VerifyResult> {
    Json(state.audit.verify_chain())
}

// --- Real Interactive PTY over WebSocket ---

async fn handle_terminal_ws(
    ws: WebSocketUpgrade,
    Query(q): Query<TermWsQuery>,
) -> impl IntoResponse {
    let cwd = resolve_root(q.cwd.as_deref());
    ws.on_upgrade(move |socket| run_pty_session(socket, cwd))
}

async fn run_pty_session(socket: WebSocket, cwd: PathBuf) {
    let pty_system = native_pty_system();
    let Ok(pair) = pty_system.openpty(PtySize {
        rows: 24,
        cols: 80,
        pixel_width: 0,
        pixel_height: 0,
    }) else {
        return;
    };

    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into());
    let mut cmd = CommandBuilder::new(shell);
    cmd.cwd(cwd);
    let Ok(mut child) = pair.slave.spawn_command(cmd) else {
        return;
    };

    let Ok(mut reader) = pair.master.try_clone_reader() else {
        return;
    };
    let Ok(mut writer) = pair.master.take_writer() else {
        return;
    };

    let (mut ws_tx, mut ws_rx) = socket.split();
    let (out_tx, mut out_rx) = tokio::sync::mpsc::channel::<Vec<u8>>(64);

    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if out_tx.blocking_send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let send_task = tokio::spawn(async move {
        while let Some(chunk) = out_rx.recv().await {
            if ws_tx
                .send(Message::Text(String::from_utf8_lossy(&chunk).to_string().into()))
                .await
                .is_err()
            {
                break;
            }
        }
    });

    while let Some(Ok(msg)) = ws_rx.next().await {
        match msg {
            Message::Text(txt) => {
                // Support JSON resize control frames: {"type":"resize","cols":120,"rows":32}
                if txt.starts_with("{\"type\":\"resize\"") {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                        let cols = v.get("cols").and_then(|x| x.as_u64()).unwrap_or(80) as u16;
                        let rows = v.get("rows").and_then(|x| x.as_u64()).unwrap_or(24) as u16;
                        let _ = pair.master.resize(PtySize {
                            rows,
                            cols,
                            pixel_width: 0,
                            pixel_height: 0,
                        });
                        continue;
                    }
                }
                if writer.write_all(txt.as_bytes()).is_err() {
                    break;
                }
                let _ = writer.flush();
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    let _ = child.kill();
    send_task.abort();
}
