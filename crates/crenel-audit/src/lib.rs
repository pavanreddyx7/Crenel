use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub seq: u64,
    pub ts: String,
    pub actor: String,
    pub event_type: String,
    pub payload_json: String,
    pub prev_hash: String,
    pub entry_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyResult {
    pub valid: bool,
    pub total_entries: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub broken_at_seq: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_hash: Option<String>,
}

fn compute_hash(
    prev_hash: &str,
    ts: &str,
    actor: &str,
    event_type: &str,
    payload_json: &str,
) -> String {
    let mut h = Sha256::new();
    h.update(prev_hash.as_bytes());
    h.update(b"|");
    h.update(ts.as_bytes());
    h.update(b"|");
    h.update(actor.as_bytes());
    h.update(b"|");
    h.update(event_type.as_bytes());
    h.update(b"|");
    h.update(payload_json.as_bytes());
    hex::encode(h.finalize())
}

pub struct AuditLog {
    path: PathBuf,
    lock: Mutex<()>,
}

impl AuditLog {
    pub fn open(data_dir: impl AsRef<Path>) -> Self {
        let dir = data_dir.as_ref();
        let _ = fs::create_dir_all(dir);
        Self {
            path: dir.join("audit.log.jsonl"),
            lock: Mutex::new(()),
        }
    }

    pub fn append(
        &self,
        actor: &str,
        event_type: &str,
        payload: &serde_json::Value,
    ) -> std::io::Result<AuditEntry> {
        let _g = self.lock.lock().expect("audit lock");
        let existing = self.read_all_unlocked();
        let (seq, prev_hash) = match existing.last() {
            Some(last) => (last.seq + 1, last.entry_hash.clone()),
            None => (0, GENESIS_HASH.to_string()),
        };
        let ts = Utc::now().to_rfc3339();
        let payload_json = serde_json::to_string(payload).unwrap_or_else(|_| "{}".into());
        let entry_hash = compute_hash(&prev_hash, &ts, actor, event_type, &payload_json);

        let entry = AuditEntry {
            seq,
            ts,
            actor: actor.to_string(),
            event_type: event_type.to_string(),
            payload_json,
            prev_hash,
            entry_hash,
        };

        let mut f = OpenOptions::new().create(true).append(true).open(&self.path)?;
        let line = serde_json::to_string(&entry)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        writeln!(f, "{line}")?;
        Ok(entry)
    }

    pub fn list_recent(&self, limit: usize) -> Vec<AuditEntry> {
        let _g = self.lock.lock().expect("audit lock");
        let mut all = self.read_all_unlocked();
        all.reverse();
        all.truncate(limit);
        all
    }

    pub fn verify_chain(&self) -> VerifyResult {
        let _g = self.lock.lock().expect("audit lock");
        let entries = self.read_all_unlocked();
        let mut expected_prev = GENESIS_HASH.to_string();
        for e in &entries {
            if e.prev_hash != expected_prev {
                return VerifyResult {
                    valid: false,
                    total_entries: entries.len(),
                    broken_at_seq: Some(e.seq),
                    head_hash: None,
                };
            }
            let recomputed = compute_hash(&e.prev_hash, &e.ts, &e.actor, &e.event_type, &e.payload_json);
            if recomputed != e.entry_hash {
                return VerifyResult {
                    valid: false,
                    total_entries: entries.len(),
                    broken_at_seq: Some(e.seq),
                    head_hash: None,
                };
            }
            expected_prev = e.entry_hash.clone();
        }
        VerifyResult {
            valid: true,
            total_entries: entries.len(),
            broken_at_seq: None,
            head_hash: entries.last().map(|e| e.entry_hash.clone()),
        }
    }

    fn read_all_unlocked(&self) -> Vec<AuditEntry> {
        let Ok(f) = fs::File::open(&self.path) else {
            return Vec::new();
        };
        BufReader::new(f)
            .lines()
            .filter_map(|l| l.ok())
            .filter_map(|l| serde_json::from_str::<AuditEntry>(&l).ok())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_chain_verifies_and_detects_tampering() {
        let tmp = std::env::temp_dir().join(format!("crenel-audit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let log = AuditLog::open(&tmp);
        log.append("user", "cmd_exec", &serde_json::json!({ "cmd": "ls" })).unwrap();
        log.append("user", "file_write", &serde_json::json!({ "path": "a.txt" })).unwrap();

        let ok = log.verify_chain();
        assert!(ok.valid && ok.total_entries == 2);

        // Tamper with the log file
        let p = tmp.join("audit.log.jsonl");
        let raw = fs::read_to_string(&p).unwrap().replace("ls", "rm -rf /");
        fs::write(&p, raw).unwrap();
        let bad = log.verify_chain();
        assert!(!bad.valid && bad.broken_at_seq == Some(0));

        let _ = fs::remove_dir_all(&tmp);
    }
}
