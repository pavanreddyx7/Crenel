use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub mod evidence;
pub mod sec;
pub use evidence::*;
pub use sec::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub root_path: String,
    pub interface_mode: String, // engineering | knowledge
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    pub provider_id: String,
    pub model_id: String,
    pub effort: String,
    pub run_state: String, // idle | running | cancelling | waiting_approval | error
    pub pinned: bool,
    pub starred: bool,
    pub archived: bool,
    pub tags: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConversationPatch {
    pub title: Option<String>,
    pub project_id: Option<Option<String>>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub effort: Option<String>,
    pub run_state: Option<String>,
    pub pinned: Option<bool>,
    pub starred: Option<bool>,
    pub archived: Option<bool>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentMeta {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    pub size_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageRecord {
    pub id: String,
    pub conv_id: String,
    pub seq: i64,
    pub role: String, // system | user | assistant
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thought: Option<String>,
    pub attachments: Vec<AttachmentMeta>,
    pub compacted: bool,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost_usd: f64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactRecord {
    pub id: String,
    pub conv_id: String,
    pub title: String,
    pub kind: String, // markdown | html | mermaid | plan
    pub content: String,
    pub request_feedback: bool,
    pub status: String, // draft | approved
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptEntry {
    pub seq: usize,
    pub timestamp: String,
    pub role: String,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thought: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
}

const COMPACT_CHAR_LIMIT: usize = 1200;

fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

pub struct CrenelStorage {
    conn: Mutex<Connection>,
    transcripts_root: PathBuf,
}

impl CrenelStorage {
    pub fn open(data_dir: impl AsRef<Path>) -> rusqlite::Result<Self> {
        let dir = data_dir.as_ref();
        let _ = fs::create_dir_all(dir);
        let conn = Connection::open(dir.join("crenel.db"))?;
        let store = Self {
            conn: Mutex::new(conn),
            transcripts_root: dir.join("conversations"),
        };
        store.migrate()?;
        Ok(store)
    }

    pub fn open_in_memory(transcripts_root: impl Into<PathBuf>) -> rusqlite::Result<Self> {
        let conn = Connection::open_in_memory()?;
        let store = Self {
            conn: Mutex::new(conn),
            transcripts_root: transcripts_root.into(),
        };
        store.migrate()?;
        Ok(store)
    }

    fn table_has_column(conn: &Connection, table: &str, col: &str) -> bool {
        let Ok(mut stmt) = conn.prepare(&format!("PRAGMA table_info({table})")) else {
            return false;
        };
        let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(1)) else {
            return false;
        };
        let found = rows.flatten().any(|name| name == col);
        found
    }

    fn table_exists(conn: &Connection, table: &str) -> bool {
        conn.query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1",
            params![table],
            |_| Ok(()),
        )
        .optional()
        .ok()
        .flatten()
        .is_some()
    }

    fn upgrade_legacy_schema(conn: &Connection) -> rusqlite::Result<()> {
        // Detect pre-v1 prototype tables (e.g. `conversations` missing `summary`/`provider_id`,
        // `messages` using `conversation_id`, `projects` using `path`).
        let legacy = (Self::table_exists(conn, "projects")
            && !Self::table_has_column(conn, "projects", "root_path"))
            || (Self::table_exists(conn, "conversations")
                && (!Self::table_has_column(conn, "conversations", "summary")
                    || !Self::table_has_column(conn, "conversations", "provider_id")))
            || (Self::table_exists(conn, "messages")
                && !Self::table_has_column(conn, "messages", "conv_id"))
            || (Self::table_exists(conn, "artifacts")
                && !Self::table_has_column(conn, "artifacts", "conv_id"));

        if legacy {
            conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
            let suffix = now_ms();
            for tbl in ["artifacts", "messages", "conversations", "projects"] {
                if Self::table_exists(conn, tbl) {
                    let _ = conn.execute_batch(&format!(
                        "ALTER TABLE {tbl} RENAME TO {tbl}_legacy_{suffix};"
                    ));
                }
            }
            conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        }
        Ok(())
    }

    fn migrate(&self) -> rusqlite::Result<()> {
        let conn = self.conn.lock().expect("db lock");
        Self::upgrade_legacy_schema(&conn)?;
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                root_path TEXT NOT NULL,
                interface_mode TEXT NOT NULL DEFAULT 'engineering',
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS conversations (
                id TEXT PRIMARY KEY,
                project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
                title TEXT NOT NULL,
                summary TEXT,
                provider_id TEXT NOT NULL,
                model_id TEXT NOT NULL,
                effort TEXT NOT NULL DEFAULT 'medium',
                run_state TEXT NOT NULL DEFAULT 'idle',
                pinned INTEGER NOT NULL DEFAULT 0,
                starred INTEGER NOT NULL DEFAULT 0,
                archived INTEGER NOT NULL DEFAULT 0,
                tags_json TEXT NOT NULL DEFAULT '[]',
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                conv_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
                seq INTEGER NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                thought TEXT,
                attachments_json TEXT NOT NULL DEFAULT '[]',
                compacted_flag INTEGER NOT NULL DEFAULT 0,
                input_tokens INTEGER NOT NULL DEFAULT 0,
                output_tokens INTEGER NOT NULL DEFAULT 0,
                cost_usd REAL NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS artifacts (
                id TEXT PRIMARY KEY,
                conv_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
                title TEXT NOT NULL,
                kind TEXT NOT NULL,
                content TEXT NOT NULL,
                request_feedback INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'draft',
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
                content,
                conv_id UNINDEXED,
                message_id UNINDEXED
            );

            CREATE INDEX IF NOT EXISTS idx_messages_conv ON messages(conv_id, seq);
            CREATE INDEX IF NOT EXISTS idx_artifacts_conv ON artifacts(conv_id, updated_at);
            CREATE INDEX IF NOT EXISTS idx_convs_sort ON conversations(pinned DESC, updated_at DESC);
            "#,
        )?;
        sec::migrate_stage2(&conn)?;
        evidence::migrate_evidence(&conn)?;
        Ok(())
    }

    // --- Projects ---

    pub fn create_project(&self, name: &str, root_path: &str) -> rusqlite::Result<Project> {
        let ts = now_ms();
        let proj = Project {
            id: Uuid::new_v4().to_string(),
            name: name.trim().to_string(),
            root_path: root_path.trim().to_string(),
            interface_mode: "engineering".into(),
            created_at: ts,
            updated_at: ts,
        };
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "INSERT INTO projects (id, name, root_path, interface_mode, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![proj.id, proj.name, proj.root_path, proj.interface_mode, proj.created_at, proj.updated_at],
        )?;
        Ok(proj)
    }

    pub fn list_projects(&self) -> rusqlite::Result<Vec<Project>> {
        let conn = self.conn.lock().expect("db lock");
        let mut stmt = conn.prepare(
            "SELECT id, name, root_path, interface_mode, created_at, updated_at FROM projects ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Project {
                id: r.get(0)?,
                name: r.get(1)?,
                root_path: r.get(2)?,
                interface_mode: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
            })
        })?;
        rows.collect()
    }

    pub fn delete_project(&self, id: &str) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().expect("db lock");
        Ok(conn.execute("DELETE FROM projects WHERE id = ?1", params![id])? > 0)
    }

    // --- Conversations ---

    pub fn create_conversation(
        &self,
        title: &str,
        project_id: Option<&str>,
        provider_id: &str,
        model_id: &str,
        effort: &str,
    ) -> rusqlite::Result<Conversation> {
        let ts = now_ms();
        let conv = Conversation {
            id: Uuid::new_v4().to_string(),
            project_id: project_id.map(|s| s.to_string()),
            title: if title.trim().is_empty() {
                "New Conversation".into()
            } else {
                title.trim().to_string()
            },
            summary: None,
            provider_id: provider_id.to_string(),
            model_id: model_id.to_string(),
            effort: effort.to_string(),
            run_state: "idle".into(),
            pinned: false,
            starred: false,
            archived: false,
            tags: Vec::new(),
            created_at: ts,
            updated_at: ts,
        };
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "INSERT INTO conversations (id, project_id, title, summary, provider_id, model_id, effort, run_state, pinned, starred, archived, tags_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, NULL, ?4, ?5, ?6, ?7, 0, 0, 0, '[]', ?8, ?9)",
            params![
                conv.id,
                conv.project_id,
                conv.title,
                conv.provider_id,
                conv.model_id,
                conv.effort,
                conv.run_state,
                conv.created_at,
                conv.updated_at
            ],
        )?;
        Ok(conv)
    }

    pub fn get_conversation(&self, id: &str) -> rusqlite::Result<Option<Conversation>> {
        let conn = self.conn.lock().expect("db lock");
        conn.query_row(
            "SELECT id, project_id, title, summary, provider_id, model_id, effort, run_state, pinned, starred, archived, tags_json, created_at, updated_at
             FROM conversations WHERE id = ?1",
            params![id],
            Self::map_conv,
        )
        .optional()
    }

    pub fn list_conversations(
        &self,
        include_archived: bool,
        project_id: Option<&str>,
        query: Option<&str>,
    ) -> rusqlite::Result<Vec<Conversation>> {
        let fts_ids = self.search_fts_conv_ids(query);
        let conn = self.conn.lock().expect("db lock");
        let mut stmt = conn.prepare(
            "SELECT id, project_id, title, summary, provider_id, model_id, effort, run_state, pinned, starred, archived, tags_json, created_at, updated_at
             FROM conversations ORDER BY pinned DESC, updated_at DESC",
        )?;
        let rows = stmt.query_map([], Self::map_conv)?;
        let needle = query
            .map(|q| q.trim().to_ascii_lowercase())
            .filter(|q| !q.is_empty());

        let mut out = Vec::new();
        for row in rows {
            let conv = row?;
            if !include_archived && conv.archived {
                continue;
            }
            if let Some(pid) = project_id {
                if conv.project_id.as_deref() != Some(pid) {
                    continue;
                }
            }
            if let Some(ref q) = needle {
                let in_title = conv.title.to_ascii_lowercase().contains(q);
                let in_tags = conv.tags.iter().any(|t| t.to_ascii_lowercase().contains(q));
                let in_fts = fts_ids.contains(&conv.id);
                if !in_title && !in_tags && !in_fts {
                    continue;
                }
            }
            out.push(conv);
        }
        Ok(out)
    }

    fn search_fts_conv_ids(&self, query: Option<&str>) -> Vec<String> {
        let Some(raw) = query.map(str::trim).filter(|s| !s.is_empty()) else {
            return Vec::new();
        };
        let safe = format!("\"{}\"", raw.replace('"', "\"\""));
        let conn = self.conn.lock().expect("db lock");
        let Ok(mut stmt) =
            conn.prepare("SELECT DISTINCT conv_id FROM messages_fts WHERE messages_fts MATCH ?1")
        else {
            return Vec::new();
        };
        stmt.query_map(params![safe], |r| r.get::<_, String>(0))
            .map(|iter| iter.filter_map(|x| x.ok()).collect())
            .unwrap_or_default()
    }

    pub fn update_conversation(
        &self,
        id: &str,
        patch: ConversationPatch,
    ) -> rusqlite::Result<Option<Conversation>> {
        let Some(mut conv) = self.get_conversation(id)? else {
            return Ok(None);
        };
        if let Some(t) = patch.title {
            if !t.trim().is_empty() {
                conv.title = t.trim().to_string();
            }
        }
        if let Some(pid) = patch.project_id {
            conv.project_id = pid;
        }
        if let Some(p) = patch.provider_id {
            conv.provider_id = p;
        }
        if let Some(m) = patch.model_id {
            conv.model_id = m;
        }
        if let Some(e) = patch.effort {
            conv.effort = e;
        }
        if let Some(s) = patch.run_state {
            conv.run_state = s;
        }
        if let Some(v) = patch.pinned {
            conv.pinned = v;
        }
        if let Some(v) = patch.starred {
            conv.starred = v;
        }
        if let Some(v) = patch.archived {
            conv.archived = v;
        }
        if let Some(v) = patch.tags {
            conv.tags = v;
        }
        conv.updated_at = now_ms();
        let tags_json = serde_json::to_string(&conv.tags).unwrap_or_else(|_| "[]".into());
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "UPDATE conversations SET project_id=?1, title=?2, provider_id=?3, model_id=?4, effort=?5, run_state=?6, pinned=?7, starred=?8, archived=?9, tags_json=?10, updated_at=?11 WHERE id=?12",
            params![
                conv.project_id,
                conv.title,
                conv.provider_id,
                conv.model_id,
                conv.effort,
                conv.run_state,
                conv.pinned as i64,
                conv.starred as i64,
                conv.archived as i64,
                tags_json,
                conv.updated_at,
                conv.id
            ],
        )?;
        Ok(Some(conv))
    }

    pub fn fork_conversation(&self, id: &str) -> rusqlite::Result<Option<Conversation>> {
        let Some(orig) = self.get_conversation(id)? else {
            return Ok(None);
        };
        let msgs = self.list_messages(id)?;
        let forked = self.create_conversation(
            &format!("{} (fork)", orig.title),
            orig.project_id.as_deref(),
            &orig.provider_id,
            &orig.model_id,
            &orig.effort,
        )?;
        for m in msgs {
            let _ = self.add_message(
                &forked.id,
                &m.role,
                &m.content,
                m.thought.as_deref(),
                &m.attachments,
                m.input_tokens,
                m.output_tokens,
                m.cost_usd,
            );
        }
        Ok(Some(forked))
    }

    pub fn delete_conversation(&self, id: &str) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().expect("db lock");
        let _ = conn.execute("DELETE FROM messages_fts WHERE conv_id = ?1", params![id]);
        let n = conn.execute("DELETE FROM conversations WHERE id = ?1", params![id])?;
        let _ = fs::remove_dir_all(self.transcripts_root.join(id));
        Ok(n > 0)
    }

    fn map_conv(r: &rusqlite::Row<'_>) -> rusqlite::Result<Conversation> {
        let tags_json: String = r.get(11)?;
        Ok(Conversation {
            id: r.get(0)?,
            project_id: r.get(1)?,
            title: r.get(2)?,
            summary: r.get(3)?,
            provider_id: r.get(4)?,
            model_id: r.get(5)?,
            effort: r.get(6)?,
            run_state: r.get(7)?,
            pinned: r.get::<_, i64>(8)? != 0,
            starred: r.get::<_, i64>(9)? != 0,
            archived: r.get::<_, i64>(10)? != 0,
            tags: serde_json::from_str(&tags_json).unwrap_or_default(),
            created_at: r.get(12)?,
            updated_at: r.get(13)?,
        })
    }

    // --- Messages & FTS5 & Transcripts ---

    #[allow(clippy::too_many_arguments)]
    pub fn add_message(
        &self,
        conv_id: &str,
        role: &str,
        content: &str,
        thought: Option<&str>,
        attachments: &[AttachmentMeta],
        input_tokens: u64,
        output_tokens: u64,
        cost_usd: f64,
    ) -> rusqlite::Result<MessageRecord> {
        let ts = now_ms();
        let attach_json = serde_json::to_string(attachments).unwrap_or_else(|_| "[]".into());
        let id = Uuid::new_v4().to_string();

        let seq = {
            let conn = self.conn.lock().expect("db lock");
            let next_seq: i64 = conn.query_row(
                "SELECT COALESCE(MAX(seq) + 1, 0) FROM messages WHERE conv_id = ?1",
                params![conv_id],
                |r| r.get(0),
            )?;
            conn.execute(
                "INSERT INTO messages (id, conv_id, seq, role, content, thought, attachments_json, compacted_flag, input_tokens, output_tokens, cost_usd, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9, ?10, ?11)",
                params![
                    id,
                    conv_id,
                    next_seq,
                    role,
                    content,
                    thought,
                    attach_json,
                    input_tokens as i64,
                    output_tokens as i64,
                    cost_usd,
                    ts
                ],
            )?;
            conn.execute(
                "INSERT INTO messages_fts (content, conv_id, message_id) VALUES (?1, ?2, ?3)",
                params![content, conv_id, id],
            )?;
            conn.execute(
                "UPDATE conversations SET updated_at = ?1 WHERE id = ?2",
                params![ts, conv_id],
            )?;
            next_seq
        };

        let _ = self.append_transcript(conv_id, seq as usize, role, content, thought);

        Ok(MessageRecord {
            id,
            conv_id: conv_id.to_string(),
            seq,
            role: role.to_string(),
            content: content.to_string(),
            thought: thought.map(|s| s.to_string()),
            attachments: attachments.to_vec(),
            compacted: false,
            input_tokens,
            output_tokens,
            cost_usd,
            created_at: ts,
        })
    }

    pub fn list_messages(&self, conv_id: &str) -> rusqlite::Result<Vec<MessageRecord>> {
        let conn = self.conn.lock().expect("db lock");
        let mut stmt = conn.prepare(
            "SELECT id, conv_id, seq, role, content, thought, attachments_json, compacted_flag, input_tokens, output_tokens, cost_usd, created_at
             FROM messages WHERE conv_id = ?1 ORDER BY seq ASC",
        )?;
        let rows = stmt.query_map(params![conv_id], |r| {
            let attach_json: String = r.get(6)?;
            Ok(MessageRecord {
                id: r.get(0)?,
                conv_id: r.get(1)?,
                seq: r.get(2)?,
                role: r.get(3)?,
                content: r.get(4)?,
                thought: r.get(5)?,
                attachments: serde_json::from_str(&attach_json).unwrap_or_default(),
                compacted: r.get::<_, i64>(7)? != 0,
                input_tokens: r.get::<_, i64>(8)? as u64,
                output_tokens: r.get::<_, i64>(9)? as u64,
                cost_usd: r.get(10)?,
                created_at: r.get(11)?,
            })
        })?;
        rows.collect()
    }

    /// Smart context compaction: marks old raw messages `compacted_flag = 1`,
    /// stores a structured checkpoint summary, and keeps `transcript_full.jsonl` intact.
    pub fn compact_conversation(&self, conv_id: &str) -> rusqlite::Result<Option<MessageRecord>> {
        let msgs = self.list_messages(conv_id)?;
        let active: Vec<&MessageRecord> = msgs.iter().filter(|m| !m.compacted).collect();
        if active.len() <= 2 {
            return Ok(None);
        }
        let fold_count = active.len() - 2;
        let to_fold = &active[..fold_count];
        let total_chars: usize = to_fold.iter().map(|m| m.content.len()).sum();
        let goal = to_fold
            .iter()
            .find(|m| m.role == "user")
            .map(|m| m.content.chars().take(120).collect::<String>())
            .unwrap_or_else(|| "Conversation context".into());

        let summary_text = format!(
            "**Compaction Checkpoint** — folded {fold_count} earlier message(s) (~{total_chars} chars).\n- **Initial Goal:** {goal}\n- **Full History:** preserved in `transcript_full.jsonl`."
        );

        {
            let conn = self.conn.lock().expect("db lock");
            for m in to_fold {
                conn.execute(
                    "UPDATE messages SET compacted_flag = 1 WHERE id = ?1",
                    params![m.id],
                )?;
            }
            conn.execute(
                "UPDATE conversations SET summary = ?1, updated_at = ?2 WHERE id = ?3",
                params![summary_text, now_ms(), conv_id],
            )?;
        }

        let checkpoint = self.add_message(conv_id, "system", &summary_text, None, &[], 0, 0, 0.0)?;
        Ok(Some(checkpoint))
    }

    fn append_transcript(
        &self,
        conv_id: &str,
        seq: usize,
        role: &str,
        content: &str,
        thought: Option<&str>,
    ) -> std::io::Result<()> {
        let dir = self.transcripts_root.join(conv_id);
        fs::create_dir_all(&dir)?;
        let timestamp = Utc::now().to_rfc3339();

        let full = TranscriptEntry {
            seq,
            timestamp: timestamp.clone(),
            role: role.to_string(),
            content: content.to_string(),
            thought: thought.map(|s| s.to_string()),
            truncated: None,
        };
        let is_trunc = content.chars().count() > COMPACT_CHAR_LIMIT;
        let compact = TranscriptEntry {
            seq,
            timestamp,
            role: role.to_string(),
            content: if is_trunc {
                content.chars().take(COMPACT_CHAR_LIMIT).collect::<String>() + "…"
            } else {
                content.to_string()
            },
            thought: thought.map(|s| {
                if s.chars().count() > 280 {
                    s.chars().take(280).collect::<String>() + "…"
                } else {
                    s.to_string()
                }
            }),
            truncated: if is_trunc { Some(true) } else { None },
        };

        Self::append_jsonl(&dir.join("transcript_full.jsonl"), &full)?;
        Self::append_jsonl(&dir.join("transcript.jsonl"), &compact)?;
        Ok(())
    }

    fn append_jsonl(path: &Path, entry: &TranscriptEntry) -> std::io::Result<()> {
        let mut f = OpenOptions::new().create(true).append(true).open(path)?;
        let line = serde_json::to_string(entry)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        writeln!(f, "{line}")
    }

    pub fn read_transcript(&self, conv_id: &str, full: bool) -> std::io::Result<Vec<TranscriptEntry>> {
        let fname = if full {
            "transcript_full.jsonl"
        } else {
            "transcript.jsonl"
        };
        let path = self.transcripts_root.join(conv_id).join(fname);
        if !path.exists() {
            return Ok(Vec::new());
        }
        let f = fs::File::open(path)?;
        let entries = BufReader::new(f)
            .lines()
            .filter_map(|l| l.ok())
            .filter_map(|l| serde_json::from_str::<TranscriptEntry>(&l).ok())
            .collect();
        Ok(entries)
    }

    // --- Artifacts ---

    pub fn create_artifact(
        &self,
        conv_id: &str,
        title: &str,
        kind: &str,
        content: &str,
        request_feedback: bool,
    ) -> rusqlite::Result<ArtifactRecord> {
        let ts = now_ms();
        let art = ArtifactRecord {
            id: Uuid::new_v4().to_string(),
            conv_id: conv_id.to_string(),
            title: title.trim().to_string(),
            kind: kind.to_string(),
            content: content.to_string(),
            request_feedback,
            status: "draft".into(),
            created_at: ts,
            updated_at: ts,
        };
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "INSERT INTO artifacts (id, conv_id, title, kind, content, request_feedback, status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                art.id,
                art.conv_id,
                art.title,
                art.kind,
                art.content,
                art.request_feedback as i64,
                art.status,
                art.created_at,
                art.updated_at
            ],
        )?;
        Ok(art)
    }

    pub fn list_artifacts(&self, conv_id: &str) -> rusqlite::Result<Vec<ArtifactRecord>> {
        let conn = self.conn.lock().expect("db lock");
        let mut stmt = conn.prepare(
            "SELECT id, conv_id, title, kind, content, request_feedback, status, created_at, updated_at
             FROM artifacts WHERE conv_id = ?1 ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map(params![conv_id], |r| {
            Ok(ArtifactRecord {
                id: r.get(0)?,
                conv_id: r.get(1)?,
                title: r.get(2)?,
                kind: r.get(3)?,
                content: r.get(4)?,
                request_feedback: r.get::<_, i64>(5)? != 0,
                status: r.get(6)?,
                created_at: r.get(7)?,
                updated_at: r.get(8)?,
            })
        })?;
        rows.collect()
    }

    pub fn update_artifact_status(&self, id: &str, status: &str) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().expect("db lock");
        Ok(conn.execute(
            "UPDATE artifacts SET status = ?1, updated_at = ?2 WHERE id = ?3",
            params![status, now_ms(), id],
        )? > 0)
    }

    pub fn delete_artifact(&self, id: &str) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().expect("db lock");
        Ok(conn.execute("DELETE FROM artifacts WHERE id = ?1", params![id])? > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fts_search_transcripts_compaction_and_artifacts() {
        let tmp = std::env::temp_dir().join(format!("crenel-storage-{}", Uuid::new_v4()));
        let db = CrenelStorage::open_in_memory(&tmp).expect("open");
        let p = db.create_project("Crenel", "/tmp/crenel").expect("project");
        let c = db
            .create_conversation("Chat 1", Some(&p.id), "ollama", "llama3.2", "medium")
            .expect("conv");

        db.add_message(&c.id, "user", "quantum pineapple research", None, &[], 5, 0, 0.0)
            .unwrap();
        let long_reply = "Here is a long reply ".repeat(100);
        db.add_message(&c.id, "assistant", &long_reply, Some("thinking"), &[], 5, 50, 0.0)
            .unwrap();
        db.add_message(&c.id, "user", "follow up question", None, &[], 3, 0, 0.0)
            .unwrap();

        // FTS5 search matches message body!
        let found = db.list_conversations(false, None, Some("pineapple")).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, c.id);

        // Compact keeps full transcript intact!
        let cp = db.compact_conversation(&c.id).unwrap();
        assert!(cp.is_some());
        let compact_tr = db.read_transcript(&c.id, false).unwrap();
        let full_tr = db.read_transcript(&c.id, true).unwrap();
        assert_eq!(compact_tr.len(), 4);
        assert_eq!(full_tr.len(), 4);
        assert_eq!(compact_tr[1].truncated, Some(true));
        assert!(full_tr[1].content.len() > 1500);

        // Artifacts
        let art = db.create_artifact(&c.id, "Plan", "markdown", "# Plan", true).unwrap();
        assert!(db.update_artifact_status(&art.id, "approved").unwrap());
        assert_eq!(db.list_artifacts(&c.id).unwrap()[0].status, "approved");

        // Fork
        let fork = db.fork_conversation(&c.id).unwrap().unwrap();
        assert!(fork.title.contains("(fork)"));
        assert_eq!(db.list_messages(&fork.id).unwrap().len(), 4);

        let _ = fs::remove_dir_all(&tmp);
    }
}
