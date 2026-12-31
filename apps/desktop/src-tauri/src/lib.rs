use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use tauri::Manager;

struct CompanionProcs(Mutex<Vec<Child>>);

fn port_listening(addr: &str) -> bool {
    addr.parse()
        .ok()
        .and_then(|sa| TcpStream::connect_timeout(&sa, Duration::from_millis(120)).ok())
        .is_some()
}

fn find_companion(name: &str) -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let direct = dir.join(name);
            if direct.is_file() {
                return Some(direct);
            }
            let lib_dir = dir.join("../lib/crenel").join(name);
            if lib_dir.is_file() {
                return Some(lib_dir);
            }
        }
    }
    None
}

fn resolve_csrf_token_path() -> PathBuf {
    if let Ok(run) = std::env::var("XDG_RUNTIME_DIR") {
        if !run.trim().is_empty() {
            return PathBuf::from(run).join("crenel").join("creneld.token");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("crenel")
        .join("run")
        .join("creneld.token")
}

#[tauri::command]
fn get_csrf_token() -> Result<String, String> {
    let path = resolve_csrf_token_path();
    let meta = std::fs::metadata(&path)
        .map_err(|e| format!("CSRF token unavailable at {}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = meta.permissions().mode();
        if mode & 0o077 != 0 {
            return Err(format!(
                "refusing insecure CSRF token permissions ({mode:o}) on {}",
                path.display()
            ));
        }
    }
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| format!("failed to read CSRF token: {e}"))?;
    let token = raw.trim().to_string();
    if token.is_empty() {
        return Err("CSRF token file is empty".into());
    }
    Ok(token)
}

#[tauri::command]
fn health_check() -> serde_json::Value {
    let bwrap = Command::new("which")
        .arg("bwrap")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    serde_json::json!({
        "ok": true,
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "bwrap_available": bwrap,
        "daemon_listening": port_listening("127.0.0.1:47821"),
        "fabric_listening": port_listening("127.0.0.1:47822")
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .manage(CompanionProcs(Mutex::new(Vec::new())))
        .setup(|app| {
            let mut spawned = Vec::new();
            if !port_listening("127.0.0.1:47822") {
                if let Some(bin) = find_companion("crenel-fabric-go") {
                    if let Ok(child) = Command::new(bin)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                    {
                        spawned.push(child);
                    }
                }
            }
            if !port_listening("127.0.0.1:47821") {
                if let Some(bin) = find_companion("creneld") {
                    if let Ok(child) = Command::new(bin)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                    {
                        spawned.push(child);
                    }
                }
            }
            if !spawned.is_empty() {
                if let Some(state) = app.try_state::<CompanionProcs>() {
                    if let Ok(mut guard) = state.0.lock() {
                        guard.extend(spawned);
                    }
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![health_check, get_csrf_token])
        .build(tauri::generate_context!())
        .expect("error while building Crenel desktop application");

    app.run(|app_handle, event| {
        if matches!(event, tauri::RunEvent::Exit | tauri::RunEvent::ExitRequested { .. }) {
            if let Some(state) = app_handle.try_state::<CompanionProcs>() {
                if let Ok(mut guard) = state.0.lock() {
                    for child in guard.iter_mut() {
                        let _ = child.kill();
                    }
                    guard.clear();
                }
            }
        }
    });
}
