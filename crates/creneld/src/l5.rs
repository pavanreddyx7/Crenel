use std::process::Command;
use std::sync::Arc;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use crenel_core::APP_VERSION;
use crenel_policy::bwrap_available;

use crate::DaemonState;

fn cmd_exists(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn routes() -> Router<Arc<DaemonState>> {
    Router::new().route("/api/diagnostics", get(handle_diagnostics))
}

async fn handle_diagnostics(State(state): State<Arc<DaemonState>>) -> Json<serde_json::Value> {
    let audit = state.audit.verify_chain();
    let vault_exists = state.paths.config_dir.join("vault.enc").exists();
    let providers = state.providers.lock().expect("providers lock").clone();
    let configured_providers = providers.iter().filter(|p| p.has_key).count();
    let fabric_online = state
        .http
        .get(format!("{}/health", state.fabric_url.trim_end_matches('/')))
        .timeout(std::time::Duration::from_millis(400))
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false);

    Json(serde_json::json!({
        "version": APP_VERSION,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "config_dir": state.paths.config_dir.display().to_string(),
        "data_dir": state.paths.data_dir.display().to_string(),
        "checks": {
            "bubblewrap": bwrap_available(),
            "chromium": cmd_exists("chromium") || cmd_exists("google-chrome"),
            "git": cmd_exists("git"),
            "go": cmd_exists("go"),
            "docker": cmd_exists("docker"),
            "vault_encrypted_file": vault_exists,
            "audit_chain_valid": audit.valid,
            "stage2_fabric_online": fabric_online,
        },
        "audit_entries": audit.total_entries,
        "configured_providers": configured_providers,
        "catalog_tools": crenel_sec::router::load_catalog(&crate::s2_hub::resolve_catalog_dir()).len(),
        "stage2_seam": {
            "ready": true,
            "go_fabric_default": "127.0.0.1:47822",
            "proxy_default": "127.0.0.1:8080",
            "note": "Stage 2 security tools & Burp-lite Proxy plug in via sidecar/Overview tab slot with zero Stage 1 rewrite."
        },
        "shortcuts": [
            { "keys": "Ctrl+B", "action": "Toggle Left Sidebar" },
            { "keys": "Ctrl+Alt+O", "action": "Toggle Overview Panel" },
            { "keys": "Ctrl+J", "action": "Toggle Terminal (PTY)" },
            { "keys": "Ctrl+K", "action": "Search Chats & Command Palette" },
            { "keys": "Ctrl+/", "action": "Focus Model Selector" },
            { "keys": "Ctrl+,", "action": "Open Settings" },
            { "keys": "Ctrl+Shift+T", "action": "Toggle Dark / Light Theme" },
            { "keys": "Ctrl+F", "action": "Search Inside Artifact" }
        ]
    }))
}
