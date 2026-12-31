use std::fs;
use std::path::PathBuf;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::CrenelStorage;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceRecord {
    pub id: String,
    pub sha256: String,
    pub label: String,
    pub kind: String, // http | scan | poc | note | log
    pub size_bytes: usize,
    pub finding_id: String,
    pub source: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceVerifyResult {
    pub id: String,
    pub intact: bool,
    pub expected_sha256: String,
    pub actual_sha256: String,
    pub preview: String,
}

pub fn migrate_evidence(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS evidence_blobs (
            id TEXT PRIMARY KEY,
            sha256 TEXT NOT NULL,
            label TEXT NOT NULL,
            kind TEXT NOT NULL DEFAULT 'note',
            size_bytes INTEGER NOT NULL DEFAULT 0,
            finding_id TEXT NOT NULL DEFAULT '',
            source TEXT NOT NULL DEFAULT 'manual',
            created_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_evidence_created ON evidence_blobs(created_at DESC);
        "#,
    )?;
    Ok(())
}

fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    hex::encode(h.finalize())
}

impl CrenelStorage {
    fn evidence_dir(&self) -> PathBuf {
        let root = self.transcripts_root.lock().expect("transcripts lock");
        root.parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("evidence")
    }

    pub fn store_evidence(
        &self,
        label: &str,
        kind: &str,
        finding_id: &str,
        source: &str,
        content: &str,
    ) -> rusqlite::Result<EvidenceRecord> {
        let dir = self.evidence_dir();
        let _ = fs::create_dir_all(&dir);
        let bytes = content.as_bytes();
        let digest = sha256_hex(bytes);
        let blob_path = dir.join(&digest);
        if !blob_path.exists() {
            let _ = fs::write(&blob_path, bytes);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&blob_path, fs::Permissions::from_mode(0o600));
            }
        }
        let rec = EvidenceRecord {
            id: Uuid::new_v4().to_string(),
            sha256: digest,
            label: label.trim().to_string(),
            kind: kind.trim().to_ascii_lowercase(),
            size_bytes: bytes.len(),
            finding_id: finding_id.trim().to_string(),
            source: source.trim().to_string(),
            created_at: Utc::now().timestamp_millis(),
        };
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "INSERT INTO evidence_blobs (id, sha256, label, kind, size_bytes, finding_id, source, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                rec.id,
                rec.sha256,
                rec.label,
                rec.kind,
                rec.size_bytes as i64,
                rec.finding_id,
                rec.source,
                rec.created_at
            ],
        )?;
        Ok(rec)
    }

    pub fn list_evidence(&self) -> rusqlite::Result<Vec<EvidenceRecord>> {
        let conn = self.conn.lock().expect("db lock");
        let mut stmt = conn.prepare(
            "SELECT id, sha256, label, kind, size_bytes, finding_id, source, created_at FROM evidence_blobs ORDER BY created_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(EvidenceRecord {
                    id: r.get(0)?,
                    sha256: r.get(1)?,
                    label: r.get(2)?,
                    kind: r.get(3)?,
                    size_bytes: r.get::<_, i64>(4)? as usize,
                    finding_id: r.get(5)?,
                    source: r.get(6)?,
                    created_at: r.get(7)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn verify_evidence(&self, id: &str) -> rusqlite::Result<Option<EvidenceVerifyResult>> {
        let conn = self.conn.lock().expect("db lock");
        let expected: Option<String> = conn
            .query_row(
                "SELECT sha256 FROM evidence_blobs WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?;
        drop(conn);
        let Some(expected_sha256) = expected else {
            return Ok(None);
        };
        let blob_path = self.evidence_dir().join(&expected_sha256);
        let (actual_sha256, preview) = match fs::read(&blob_path) {
            Ok(bytes) => {
                let d = sha256_hex(&bytes);
                let text = String::from_utf8_lossy(&bytes);
                let prev: String = text.chars().take(600).collect();
                (d, prev)
            }
            Err(_) => ("MISSING".into(), "[blob missing on disk]".into()),
        };
        Ok(Some(EvidenceVerifyResult {
            id: id.to_string(),
            intact: actual_sha256 == expected_sha256,
            expected_sha256,
            actual_sha256,
            preview,
        }))
    }

    pub fn delete_evidence(&self, id: &str) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().expect("db lock");
        let n = conn.execute("DELETE FROM evidence_blobs WHERE id = ?1", params![id])?;
        Ok(n > 0)
    }
}

#[cfg(test)]
mod evidence_tests {
    use super::*;

    #[test]
    fn stores_verifies_and_detects_tampered_evidence_blob() {
        let tmp = std::env::temp_dir().join(format!("crenel-ev-test-{}", Uuid::new_v4()));
        let store = CrenelStorage::open_in_memory(tmp.join("conversations")).unwrap();
        let rec = store
            .store_evidence("PoC Header", "http", "f-1", "proxy", "GET /admin HTTP/1.1\r\n")
            .unwrap();
        assert_eq!(store.list_evidence().unwrap().len(), 1);
        let ok = store.verify_evidence(&rec.id).unwrap().unwrap();
        assert!(ok.intact);

        // Tamper with disk blob and verify failure is detected
        let _ = fs::write(tmp.join("evidence").join(&rec.sha256), b"tampered");
        let bad = store.verify_evidence(&rec.id).unwrap().unwrap();
        assert!(!bad.intact);
        let _ = fs::remove_dir_all(&tmp);
    }
}
