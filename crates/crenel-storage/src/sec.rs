use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::CrenelStorage;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetRecord {
    pub id: String,
    pub kind: String, // domain | host | ip | repo | cloud_account | endpoint
    pub value: String,
    pub source: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FindingRecord {
    pub id: String,
    pub fingerprint: String,
    pub title: String,
    pub severity: String, // critical | high | medium | low | info
    pub cvss: f64,
    pub cwe: String,
    pub owasp: String,
    pub status: String, // open | confirmed | false_positive | duplicate | remediated
    pub asset: String,
    pub endpoint: String,
    pub tool_source: String,
    pub evidence: String,
    pub remediation: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewFindingInput {
    pub title: String,
    pub severity: String,
    #[serde(default)]
    pub cvss: f64,
    #[serde(default)]
    pub cwe: String,
    #[serde(default)]
    pub owasp: String,
    #[serde(default)]
    pub asset: String,
    #[serde(default)]
    pub endpoint: String,
    #[serde(default = "default_tool_source")]
    pub tool_source: String,
    #[serde(default)]
    pub evidence: String,
    #[serde(default)]
    pub remediation: String,
}

fn default_tool_source() -> String {
    "manual".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphEdge {
    pub id: String,
    pub src_id: String,
    pub src_label: String,
    pub dst_id: String,
    pub dst_label: String,
    pub relation: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphSnapshot {
    pub assets: Vec<AssetRecord>,
    pub findings: Vec<FindingRecord>,
    pub edges: Vec<GraphEdge>,
}

fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

pub fn finding_fingerprint(title: &str, asset: &str, endpoint: &str) -> String {
    let mut h = Sha256::new();
    h.update(title.trim().to_ascii_lowercase().as_bytes());
    h.update(b"|");
    h.update(asset.trim().to_ascii_lowercase().as_bytes());
    h.update(b"|");
    h.update(endpoint.trim().to_ascii_lowercase().as_bytes());
    hex::encode(h.finalize())
}

pub fn migrate_stage2(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS assets (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            value TEXT NOT NULL,
            source TEXT NOT NULL DEFAULT 'manual',
            created_at INTEGER NOT NULL,
            UNIQUE(kind, value)
        );

        CREATE TABLE IF NOT EXISTS services (
            id TEXT PRIMARY KEY,
            asset_id TEXT NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
            port INTEGER NOT NULL,
            proto TEXT NOT NULL DEFAULT 'tcp',
            name TEXT NOT NULL DEFAULT '',
            banner TEXT NOT NULL DEFAULT ''
        );

        CREATE TABLE IF NOT EXISTS endpoints (
            id TEXT PRIMARY KEY,
            asset_id TEXT NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
            method TEXT NOT NULL,
            url TEXT NOT NULL,
            auth_required INTEGER NOT NULL DEFAULT 0,
            notes TEXT NOT NULL DEFAULT ''
        );

        CREATE TABLE IF NOT EXISTS findings (
            id TEXT PRIMARY KEY,
            fingerprint TEXT NOT NULL UNIQUE,
            title TEXT NOT NULL,
            severity TEXT NOT NULL,
            cvss REAL NOT NULL DEFAULT 0.0,
            cwe TEXT NOT NULL DEFAULT '',
            owasp TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'open',
            asset TEXT NOT NULL DEFAULT '',
            endpoint TEXT NOT NULL DEFAULT '',
            tool_source TEXT NOT NULL DEFAULT 'manual',
            evidence TEXT NOT NULL DEFAULT '',
            remediation TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS edges (
            id TEXT PRIMARY KEY,
            src_id TEXT NOT NULL,
            src_label TEXT NOT NULL,
            dst_id TEXT NOT NULL,
            dst_label TEXT NOT NULL,
            relation TEXT NOT NULL,
            created_at INTEGER NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_findings_sev ON findings(severity, status, updated_at DESC);
        "#,
    )?;
    Ok(())
}

fn row_to_finding(row: &rusqlite::Row<'_>) -> rusqlite::Result<FindingRecord> {
    Ok(FindingRecord {
        id: row.get(0)?,
        fingerprint: row.get(1)?,
        title: row.get(2)?,
        severity: row.get(3)?,
        cvss: row.get(4)?,
        cwe: row.get(5)?,
        owasp: row.get(6)?,
        status: row.get(7)?,
        asset: row.get(8)?,
        endpoint: row.get(9)?,
        tool_source: row.get(10)?,
        evidence: row.get(11)?,
        remediation: row.get(12)?,
        created_at: row.get(13)?,
        updated_at: row.get(14)?,
    })
}

impl CrenelStorage {
    pub fn upsert_asset(&self, kind: &str, value: &str, source: &str) -> rusqlite::Result<AssetRecord> {
        let conn = self.conn.lock().expect("db lock");
        let k = kind.trim().to_ascii_lowercase();
        let v = value.trim().to_string();
        if let Some(existing) = conn
            .query_row(
                "SELECT id, kind, value, source, created_at FROM assets WHERE kind = ?1 AND value = ?2",
                params![k, v],
                |r| {
                    Ok(AssetRecord {
                        id: r.get(0)?,
                        kind: r.get(1)?,
                        value: r.get(2)?,
                        source: r.get(3)?,
                        created_at: r.get(4)?,
                    })
                },
            )
            .optional()?
        {
            return Ok(existing);
        }
        let rec = AssetRecord {
            id: Uuid::new_v4().to_string(),
            kind: k,
            value: v,
            source: source.trim().to_string(),
            created_at: now_ms(),
        };
        conn.execute(
            "INSERT INTO assets (id, kind, value, source, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![rec.id, rec.kind, rec.value, rec.source, rec.created_at],
        )?;
        Ok(rec)
    }

    pub fn list_assets(&self) -> rusqlite::Result<Vec<AssetRecord>> {
        let conn = self.conn.lock().expect("db lock");
        let mut stmt = conn.prepare(
            "SELECT id, kind, value, source, created_at FROM assets ORDER BY created_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(AssetRecord {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    value: r.get(2)?,
                    source: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Inserts a finding deduplicated by SHA-256 fingerprint.
    /// Returns `(record, true)` when newly inserted, or `(existing, false)` when deduplicated.
    pub fn upsert_finding(&self, input: NewFindingInput) -> rusqlite::Result<(FindingRecord, bool)> {
        let fp = finding_fingerprint(&input.title, &input.asset, &input.endpoint);
        let conn = self.conn.lock().expect("db lock");
        if let Some(existing) = conn
            .query_row(
                "SELECT id, fingerprint, title, severity, cvss, cwe, owasp, status, asset, endpoint, tool_source, evidence, remediation, created_at, updated_at FROM findings WHERE fingerprint = ?1",
                params![fp],
                row_to_finding,
            )
            .optional()?
        {
            return Ok((existing, false));
        }

        let sev = match input.severity.trim().to_ascii_lowercase().as_str() {
            "critical" | "high" | "medium" | "low" | "info" => {
                input.severity.trim().to_ascii_lowercase()
            }
            _ => "medium".into(),
        };
        let ts = now_ms();
        let rec = FindingRecord {
            id: Uuid::new_v4().to_string(),
            fingerprint: fp,
            title: input.title.trim().to_string(),
            severity: sev,
            cvss: input.cvss.clamp(0.0, 10.0),
            cwe: input.cwe.trim().to_string(),
            owasp: input.owasp.trim().to_string(),
            status: "open".into(),
            asset: input.asset.trim().to_string(),
            endpoint: input.endpoint.trim().to_string(),
            tool_source: input.tool_source.trim().to_string(),
            evidence: input.evidence,
            remediation: input.remediation,
            created_at: ts,
            updated_at: ts,
        };
        conn.execute(
            r#"INSERT INTO findings
            (id, fingerprint, title, severity, cvss, cwe, owasp, status, asset, endpoint, tool_source, evidence, remediation, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)"#,
            params![
                rec.id,
                rec.fingerprint,
                rec.title,
                rec.severity,
                rec.cvss,
                rec.cwe,
                rec.owasp,
                rec.status,
                rec.asset,
                rec.endpoint,
                rec.tool_source,
                rec.evidence,
                rec.remediation,
                rec.created_at,
                rec.updated_at
            ],
        )?;
        Ok((rec, true))
    }

    pub fn list_findings(&self) -> rusqlite::Result<Vec<FindingRecord>> {
        let conn = self.conn.lock().expect("db lock");
        let mut stmt = conn.prepare(
            "SELECT id, fingerprint, title, severity, cvss, cwe, owasp, status, asset, endpoint, tool_source, evidence, remediation, created_at, updated_at FROM findings ORDER BY CASE severity WHEN 'critical' THEN 0 WHEN 'high' THEN 1 WHEN 'medium' THEN 2 WHEN 'low' THEN 3 ELSE 4 END, updated_at DESC",
        )?;
        let rows = stmt.query_map([], row_to_finding)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn update_finding_status(&self, id: &str, status: &str) -> rusqlite::Result<Option<FindingRecord>> {
        let st = match status.trim().to_ascii_lowercase().as_str() {
            "open" | "confirmed" | "false_positive" | "duplicate" | "remediated" => {
                status.trim().to_ascii_lowercase()
            }
            _ => "open".into(),
        };
        let conn = self.conn.lock().expect("db lock");
        let changed = conn.execute(
            "UPDATE findings SET status = ?1, updated_at = ?2 WHERE id = ?3",
            params![st, now_ms(), id],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        conn.query_row(
            "SELECT id, fingerprint, title, severity, cvss, cwe, owasp, status, asset, endpoint, tool_source, evidence, remediation, created_at, updated_at FROM findings WHERE id = ?1",
            params![id],
            row_to_finding,
        )
        .optional()
    }

    pub fn delete_finding(&self, id: &str) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().expect("db lock");
        let n = conn.execute("DELETE FROM findings WHERE id = ?1", params![id])?;
        Ok(n > 0)
    }

    pub fn create_edge(
        &self,
        src_id: &str,
        src_label: &str,
        dst_id: &str,
        dst_label: &str,
        relation: &str,
    ) -> rusqlite::Result<GraphEdge> {
        let edge = GraphEdge {
            id: Uuid::new_v4().to_string(),
            src_id: src_id.trim().to_string(),
            src_label: src_label.trim().to_string(),
            dst_id: dst_id.trim().to_string(),
            dst_label: dst_label.trim().to_string(),
            relation: relation.trim().to_string(),
            created_at: now_ms(),
        };
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "INSERT INTO edges (id, src_id, src_label, dst_id, dst_label, relation, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![edge.id, edge.src_id, edge.src_label, edge.dst_id, edge.dst_label, edge.relation, edge.created_at],
        )?;
        Ok(edge)
    }

    pub fn list_edges(&self) -> rusqlite::Result<Vec<GraphEdge>> {
        let conn = self.conn.lock().expect("db lock");
        let mut stmt = conn.prepare(
            "SELECT id, src_id, src_label, dst_id, dst_label, relation, created_at FROM edges ORDER BY created_at ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(GraphEdge {
                    id: r.get(0)?,
                    src_id: r.get(1)?,
                    src_label: r.get(2)?,
                    dst_id: r.get(3)?,
                    dst_label: r.get(4)?,
                    relation: r.get(5)?,
                    created_at: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn delete_edge(&self, id: &str) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().expect("db lock");
        let n = conn.execute("DELETE FROM edges WHERE id = ?1", params![id])?;
        Ok(n > 0)
    }

    pub fn graph_snapshot(&self) -> rusqlite::Result<GraphSnapshot> {
        Ok(GraphSnapshot {
            assets: self.list_assets()?,
            findings: self.list_findings()?,
            edges: self.list_edges()?,
        })
    }
}

#[cfg(test)]
mod sec_tests {
    use super::*;

    #[test]
    fn findings_dedup_triage_and_graph_edges() {
        let store = CrenelStorage::open_in_memory(std::env::temp_dir().join("crenel-sec-test")).unwrap();
        let (f1, created1) = store
            .upsert_finding(NewFindingInput {
                title: "BOLA on /api/v1/accounts".into(),
                severity: "high".into(),
                cvss: 8.1,
                cwe: "CWE-639".into(),
                owasp: "API1:2023".into(),
                asset: "api.local".into(),
                endpoint: "/api/v1/accounts/{id}".into(),
                tool_source: "repeater".into(),
                evidence: "GET /api/v1/accounts/2 returned 200".into(),
                remediation: "Verify tenant ownership server-side".into(),
            })
            .unwrap();
        assert!(created1);

        let (f2, created2) = store
            .upsert_finding(NewFindingInput {
                title: "bola on /api/v1/accounts".into(),
                severity: "high".into(),
                cvss: 8.1,
                cwe: "CWE-639".into(),
                owasp: "API1:2023".into(),
                asset: "API.LOCAL".into(),
                endpoint: "/api/v1/accounts/{id}".into(),
                tool_source: "manual".into(),
                evidence: "dup".into(),
                remediation: "".into(),
            })
            .unwrap();
        assert!(!created2);
        assert_eq!(f1.id, f2.id);

        let updated = store.update_finding_status(&f1.id, "confirmed").unwrap().unwrap();
        assert_eq!(updated.status, "confirmed");

        let a = store.upsert_asset("domain", "api.local", "manual").unwrap();
        let edge = store.create_edge(&a.id, "api.local", &f1.id, "BOLA on accounts", "exposes").unwrap();
        let snap = store.graph_snapshot().unwrap();
        assert_eq!(snap.assets.len(), 1);
        assert_eq!(snap.findings.len(), 1);
        assert_eq!(snap.edges.len(), 1);
        assert_eq!(snap.edges[0].id, edge.id);
    }
}
