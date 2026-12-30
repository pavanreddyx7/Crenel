use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationRun {
    pub id: String,
    pub ts: String,
    pub status: String, // ok | error
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Automation {
    pub id: String,
    pub display_name: String,
    pub cron_expr: String, // 5-field cron (optional CRON_TZ=...)
    pub prompt: String,
    pub reuse_conv: bool,
    /// ALWAYS starts disabled until user explicitly reviews permissions & clicks Enable.
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_status: Option<String>,
    #[serde(default)]
    pub runs: Vec<AutomationRun>,
}

pub fn validate_cron(expr: &str) -> bool {
    let trimmed = expr.trim();
    let core = if let Some(rest) = trimmed.strip_prefix("CRON_TZ=") {
        rest.split_once(' ').map(|(_, r)| r.trim()).unwrap_or("")
    } else {
        trimmed
    };
    core.split_whitespace().count() == 5
}

pub struct SchedulerStore {
    path: PathBuf,
    lock: Mutex<()>,
}

impl SchedulerStore {
    pub fn open(config_dir: impl AsRef<Path>) -> Self {
        let dir = config_dir.as_ref();
        let _ = fs::create_dir_all(dir);
        Self {
            path: dir.join("automations.json"),
            lock: Mutex::new(()),
        }
    }

    pub fn list(&self) -> Vec<Automation> {
        let _g = self.lock.lock().expect("sched lock");
        self.load_unlocked()
    }

    pub fn create(&self, display_name: &str, cron_expr: &str, prompt: &str, reuse_conv: bool) -> Result<Automation, String> {
        if !validate_cron(cron_expr) {
            return Err("cron_expr must have 5 fields (optionally prefixed with CRON_TZ=Zone/Name)".into());
        }
        let _g = self.lock.lock().expect("sched lock");
        let mut all = self.load_unlocked();
        let auto = Automation {
            id: Uuid::new_v4().to_string(),
            display_name: display_name.trim().to_string(),
            cron_expr: cron_expr.trim().to_string(),
            prompt: prompt.trim().to_string(),
            reuse_conv,
            enabled: false, // Safety gate: ALWAYS disabled by default!
            last_run_at: None,
            last_status: None,
            runs: Vec::new(),
        };
        all.insert(0, auto.clone());
        self.save_unlocked(&all);
        Ok(auto)
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Option<Automation> {
        let _g = self.lock.lock().expect("sched lock");
        let mut all = self.load_unlocked();
        let item = all.iter_mut().find(|a| a.id == id)?;
        item.enabled = enabled;
        let out = item.clone();
        self.save_unlocked(&all);
        Some(out)
    }

    pub fn record_run(&self, id: &str, status: &str, summary: &str) -> Option<Automation> {
        let _g = self.lock.lock().expect("sched lock");
        let mut all = self.load_unlocked();
        let item = all.iter_mut().find(|a| a.id == id)?;
        let ts = Utc::now().to_rfc3339();
        item.last_run_at = Some(ts.clone());
        item.last_status = Some(status.to_string());
        item.runs.insert(
            0,
            AutomationRun {
                id: Uuid::new_v4().to_string(),
                ts,
                status: status.to_string(),
                summary: summary.to_string(),
            },
        );
        item.runs.truncate(20);
        let out = item.clone();
        self.save_unlocked(&all);
        Some(out)
    }

    pub fn delete(&self, id: &str) -> bool {
        let _g = self.lock.lock().expect("sched lock");
        let mut all = self.load_unlocked();
        let before = all.len();
        all.retain(|a| a.id != id);
        if all.len() < before {
            self.save_unlocked(&all);
            true
        } else {
            false
        }
    }

    fn load_unlocked(&self) -> Vec<Automation> {
        fs::read_to_string(&self.path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save_unlocked(&self, all: &[Automation]) {
        if let Ok(json) = serde_json::to_string_pretty(all) {
            let _ = fs::write(&self.path, json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automations_start_disabled_and_validate_cron() {
        assert!(validate_cron("0 9 * * *"));
        assert!(validate_cron("CRON_TZ=UTC */15 * * * *"));
        assert!(!validate_cron("bad cron"));

        let tmp = std::env::temp_dir().join(format!("crenel-sched-{}", Uuid::new_v4()));
        let store = SchedulerStore::open(&tmp);
        let a = store.create("Daily Digest", "0 9 * * *", "Summarize commits", false).unwrap();
        assert!(!a.enabled, "new automation MUST start disabled!");

        let enabled = store.set_enabled(&a.id, true).unwrap();
        assert!(enabled.enabled);

        let ran = store.record_run(&a.id, "ok", "Test run completed").unwrap();
        assert_eq!(ran.runs.len(), 1);
        assert!(store.delete(&a.id));

        let _ = fs::remove_dir_all(&tmp);
    }
}
