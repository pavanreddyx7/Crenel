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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngagementInfo {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub db_path: String,
    pub evidence_dir: String,
    pub scope_path: String,
    pub created_at: i64,
    #[serde(default)]
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EngagementMeta {
    id: String,
    name: String,
    #[serde(default)]
    description: String,
    created_at: i64,
}

pub struct CrenelStorage {
    conn: Mutex<Connection>,
    transcripts_root: Mutex<PathBuf>,
    data_root: Option<PathBuf>,
    active_engagement: Mutex<String>,
}

fn validate_engagement_id(id: &str) -> rusqlite::Result<String> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed.len() > 48 {
        return Err(rusqlite::Error::InvalidParameterName(
            "engagement id must be 1..=48 characters".into(),
        ));
    }
    let bytes = trimmed.as_bytes();
    if !bytes[0].is_ascii_alphanumeric() {
        return Err(rusqlite::Error::InvalidParameterName(
            "engagement id must start with an ASCII letter or digit".into(),
        ));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(rusqlite::Error::InvalidParameterName(
            "engagement id may only contain lowercase letters, digits, '-' or '_'".into(),
        ));
    }
    Ok(trimmed.to_string())
}

fn slugify_engagement_id(name: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in name.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 36 {
            break;
        }
    }
    let trimmed = out.trim_end_matches('-').to_string();
    if trimmed.is_empty() {
        format!("eng-{}", &Uuid::new_v4().to_string()[..8])
    } else {
        trimmed
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    if !src.exists() {
        return Ok(());
    }
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else if !target.exists() {
            let _ = fs::copy(entry.path(), &target);
        }
    }
    Ok(())
}

impl CrenelStorage {
    pub fn open(data_dir: impl AsRef<Path>) -> rusqlite::Result<Self> {
        let dir = data_dir.as_ref();
        let _ = fs::create_dir_all(dir);
        let conn = Connection::open(dir.join("crenel.db"))?;
        let store = Self {
            conn: Mutex::new(conn),
            transcripts_root: Mutex::new(dir.join("conversations")),
            data_root: None,
            active_engagement: Mutex::new("default".into()),
        };
        store.migrate()?;
        Ok(store)
    }

    /// Opens Crenel storage with physical per-engagement isolation under
    /// `<data_dir>/engagements/<id>/{crenel.db,conversations/,evidence/,scope.json}`.
    /// Non-destructively copies any legacy `<data_dir>/crenel.db` into `engagements/default/`.
    pub fn open_with_engagements(
        data_dir: impl AsRef<Path>,
        seed_scope_path: Option<&Path>,
    ) -> rusqlite::Result<Self> {
        let root = data_dir.as_ref().to_path_buf();
        let eng_root = root.join("engagements");
        let default_dir = eng_root.join("default");
        let _ = fs::create_dir_all(&default_dir);

        // Non-destructive copy migration from legacy root DB into engagements/default
        let legacy_db = root.join("crenel.db");
        let default_db = default_dir.join("crenel.db");
        if legacy_db.exists() && !default_db.exists() {
            let _ = fs::copy(&legacy_db, &default_db);
            for suffix in ["-wal", "-shm"] {
                let sidecar = root.join(format!("crenel.db{suffix}"));
                if sidecar.exists() {
                    let _ = fs::copy(&sidecar, default_dir.join(format!("crenel.db{suffix}")));
                }
            }
            let _ = copy_dir_recursive(&root.join("conversations"), &default_dir.join("conversations"));
            let _ = copy_dir_recursive(&root.join("evidence"), &default_dir.join("evidence"));
        }

        // Seed default scope.json if missing
        let default_scope = default_dir.join("scope.json");
        if !default_scope.exists() {
            if let Some(seed) = seed_scope_path {
                if seed.exists() {
                    let _ = fs::copy(seed, &default_scope);
                }
            }
        }

        // Initialize engagement registry if missing
        let registry_path = eng_root.join("engagements.json");
        if !registry_path.exists() {
            let initial = vec![EngagementMeta {
                id: "default".into(),
                name: "Default Engagement".into(),
                description: "Primary isolated workspace".into(),
                created_at: now_ms(),
            }];
            if let Ok(json) = serde_json::to_string_pretty(&initial) {
                let _ = fs::write(&registry_path, json);
            }
        }

        let active_file = eng_root.join("active_engagement.txt");
        let active_id = fs::read_to_string(&active_file)
            .ok()
            .and_then(|s| validate_engagement_id(&s).ok())
            .filter(|id| eng_root.join(id).is_dir())
            .unwrap_or_else(|| "default".into());
        let active_dir = eng_root.join(&active_id);
        let _ = fs::create_dir_all(active_dir.join("conversations"));
        let _ = fs::create_dir_all(active_dir.join("evidence"));

        let conn = Connection::open(active_dir.join("crenel.db"))?;
        let store = Self {
            conn: Mutex::new(conn),
            transcripts_root: Mutex::new(active_dir.join("conversations")),
            data_root: Some(root),
            active_engagement: Mutex::new(active_id),
        };
        store.migrate()?;
        Ok(store)
    }

    pub fn active_engagement_id(&self) -> String {
        self.active_engagement
            .lock()
            .expect("engagement lock")
            .clone()
    }

    pub fn active_engagement_dir(&self) -> Option<PathBuf> {
        let root = self.data_root.as_ref()?;
        let id = self.active_engagement_id();
        Some(root.join("engagements").join(id))
    }

    fn read_engagement_registry(&self) -> Vec<EngagementMeta> {
        let Some(root) = &self.data_root else {
            return vec![EngagementMeta {
                id: "default".into(),
                name: "Default Engagement".into(),
                description: String::new(),
                created_at: now_ms(),
            }];
        };
        let path = root.join("engagements").join("engagements.json");
        fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<EngagementMeta>>(&s).ok())
            .unwrap_or_else(|| {
                vec![EngagementMeta {
                    id: "default".into(),
                    name: "Default Engagement".into(),
                    description: String::new(),
                    created_at: now_ms(),
                }]
            })
    }

    fn save_engagement_registry(&self, metas: &[EngagementMeta]) {
        let Some(root) = &self.data_root else { return };
        let path = root.join("engagements").join("engagements.json");
        if let Ok(json) = serde_json::to_string_pretty(metas) {
            let _ = fs::write(path, json);
        }
    }

    fn meta_to_info(&self, m: EngagementMeta, active_id: &str) -> EngagementInfo {
        let dir = self
            .data_root
            .as_ref()
            .map(|r| r.join("engagements").join(&m.id))
            .unwrap_or_else(|| PathBuf::from("."));
        EngagementInfo {
            active: m.id == active_id,
            db_path: dir.join("crenel.db").display().to_string(),
            evidence_dir: dir.join("evidence").display().to_string(),
            scope_path: dir.join("scope.json").display().to_string(),
            id: m.id,
            name: m.name,
            description: m.description,
            created_at: m.created_at,
        }
    }

    pub fn list_engagements(&self) -> Vec<EngagementInfo> {
        let active_id = self.active_engagement_id();
        self.read_engagement_registry()
            .into_iter()
            .map(|m| self.meta_to_info(m, &active_id))
            .collect()
    }

    pub fn create_engagement(
        &self,
        name: &str,
        description: &str,
        seed_scope_json: Option<&str>,
    ) -> rusqlite::Result<EngagementInfo> {
        let Some(root) = &self.data_root else {
            return Err(rusqlite::Error::InvalidParameterName(
                "engagements mode is not enabled".into(),
            ));
        };
        let clean_name = name.trim();
        if clean_name.is_empty() {
            return Err(rusqlite::Error::InvalidParameterName(
                "engagement name cannot be empty".into(),
            ));
        }
        let mut metas = self.read_engagement_registry();
        let mut id = slugify_engagement_id(clean_name);
        if metas.iter().any(|m| m.id == id) {
            id = format!("{}-{}", &id[..id.len().min(36)], &Uuid::new_v4().to_string()[..6]);
        }
        let id = validate_engagement_id(&id)?;
        let dir = root.join("engagements").join(&id);
        let _ = fs::create_dir_all(dir.join("conversations"));
        let _ = fs::create_dir_all(dir.join("evidence"));
        if let Some(scope_json) = seed_scope_json {
            let _ = fs::write(dir.join("scope.json"), scope_json);
        }
        // Pre-migrate the new DB so it is ready immediately
        let new_conn = Connection::open(dir.join("crenel.db"))?;
        let temp_store = Self {
            conn: Mutex::new(new_conn),
            transcripts_root: Mutex::new(dir.join("conversations")),
            data_root: None,
            active_engagement: Mutex::new(id.clone()),
        };
        temp_store.migrate()?;
        drop(temp_store);

        let meta = EngagementMeta {
            id: id.clone(),
            name: clean_name.to_string(),
            description: description.trim().to_string(),
            created_at: now_ms(),
        };
        metas.push(meta.clone());
        self.save_engagement_registry(&metas);
        let active_id = self.active_engagement_id();
        Ok(self.meta_to_info(meta, &active_id))
    }

    pub fn switch_engagement(&self, id: &str) -> rusqlite::Result<EngagementInfo> {
        let Some(root) = &self.data_root else {
            return Err(rusqlite::Error::InvalidParameterName(
                "engagements mode is not enabled".into(),
            ));
        };
        let valid_id = validate_engagement_id(id)?;
        let metas = self.read_engagement_registry();
        let meta = metas
            .into_iter()
            .find(|m| m.id == valid_id)
            .ok_or_else(|| {
                rusqlite::Error::InvalidParameterName(format!("unknown engagement: {valid_id}"))
            })?;
        let dir = root.join("engagements").join(&valid_id);
        let _ = fs::create_dir_all(dir.join("conversations"));
        let _ = fs::create_dir_all(dir.join("evidence"));

        let new_conn = Connection::open(dir.join("crenel.db"))?;
        let temp_store = Self {
            conn: Mutex::new(new_conn),
            transcripts_root: Mutex::new(dir.join("conversations")),
            data_root: None,
            active_engagement: Mutex::new(valid_id.clone()),
        };
        temp_store.migrate()?;
        let migrated_conn = temp_store.conn.into_inner().expect("db lock");

        {
            let mut conn_guard = self.conn.lock().expect("db lock");
            *conn_guard = migrated_conn;
        }
        {
            let mut tr_guard = self.transcripts_root.lock().expect("transcripts lock");
            *tr_guard = dir.join("conversations");
        }
        {
            let mut active_guard = self.active_engagement.lock().expect("engagement lock");
            *active_guard = valid_id.clone();
        }
        let _ = fs::write(
            root.join("engagements").join("active_engagement.txt"),
            &valid_id,
        );
        Ok(self.meta_to_info(meta, &valid_id))
    }

    pub fn open_in_memory(transcripts_root: impl Into<PathBuf>) -> rusqlite::Result<Self> {
        let conn = Connection::open_in_memory()?;
        let store = Self {
            conn: Mutex::new(conn),
            transcripts_root: Mutex::new(transcripts_root.into()),
            data_root: None,
            active_engagement: Mutex::new("default".into()),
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
        let tr_root = self.transcripts_root.lock().expect("transcripts lock").clone();
        let _ = fs::remove_dir_all(tr_root.join(id));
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
        let dir = self
            .transcripts_root
            .lock()
            .expect("transcripts lock")
            .join(conv_id);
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
        let path = self
            .transcripts_root
            .lock()
            .expect("transcripts lock")
            .join(conv_id)
            .join(fname);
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

    #[test]
    fn engagement_isolation_migrates_and_separates_dbs() {
        let tmp = std::env::temp_dir().join(format!("crenel-eng-test-{}", Uuid::new_v4()));
        // Seed a legacy DB at root
        {
            let legacy = CrenelStorage::open(&tmp).unwrap();
            let c = legacy
                .create_conversation("Legacy Alpha", None, "openrouter", "openrouter/free", "medium")
                .unwrap();
            legacy
                .store_evidence("alpha-ev", "note", "", "test", "client-a-secret-body")
                .unwrap();
            assert_eq!(c.title, "Legacy Alpha");
        }

        // Open with engagements -> copies legacy into engagements/default
        let store = CrenelStorage::open_with_engagements(&tmp, None).unwrap();
        assert_eq!(store.active_engagement_id(), "default");
        assert_eq!(store.list_conversations(false, None, None).unwrap().len(), 1);
        assert_eq!(store.list_evidence().unwrap().len(), 1);

        // Create second isolated engagement and switch to it
        let beta = store
            .create_engagement("Client Beta", "External pentest", Some(r#"{"allowed_domains":["beta.test"]}"#))
            .unwrap();
        assert_ne!(beta.id, "default");
        store.switch_engagement(&beta.id).unwrap();
        assert_eq!(store.active_engagement_id(), beta.id);
        assert!(store.list_conversations(false, None, None).unwrap().is_empty());
        assert!(store.list_evidence().unwrap().is_empty());

        store
            .create_conversation("Beta Only", None, "openrouter", "openrouter/free", "medium")
            .unwrap();
        assert_eq!(store.list_conversations(false, None, None).unwrap().len(), 1);

        // Switch back -> Client Beta data is physically absent from default
        store.switch_engagement("default").unwrap();
        let default_convs = store.list_conversations(false, None, None).unwrap();
        assert_eq!(default_convs.len(), 1);
        assert_eq!(default_convs[0].title, "Legacy Alpha");

        // Path traversal rejected
        assert!(store.switch_engagement("../escape").is_err());

        let _ = fs::remove_dir_all(&tmp);
    }
}
