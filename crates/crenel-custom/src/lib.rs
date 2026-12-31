use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const RULE_MAX_BYTES: usize = 24_000;
pub const TOTAL_RULES_TOKEN_BUDGET: usize = 20_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredRule {
    pub path: String,
    pub scope: String, // workspace | global
    pub bytes: usize,
    pub est_tokens: usize,
    pub truncated: bool,
    pub demoted_to_pointer: bool,
    pub preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredSkill {
    pub name: String,
    pub description: String,
    pub path: String,
    pub scope: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub kind: String, // builtin | local
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomAgentDef {
    pub id: String,
    pub name: String,
    pub role: String,
    pub model_hint: String,
    pub system_prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    pub name: String,
    pub transport: String, // stdio | http | streamable-http
    pub target: String,    // command or https://.../mcp
    pub enabled: bool,
}

/// Normalized tool definition discovered from a live MCP server via `tools/list`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolSchema {
    pub server: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub input_schema: serde_json::Value,
    pub source: String, // always "mcp:<server>"
}

/// Live connection state of a configured MCP server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerStatus {
    pub name: String,
    pub transport: String,
    pub target: String,
    pub enabled: bool,
    pub connected: bool,
    pub tool_count: usize,
    #[serde(default)]
    pub tools: Vec<McpToolSchema>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

/// Normalizes an MCP JSON-RPC `tools/list` response (`result.tools` or bare `{ tools: [...] }`).
pub fn normalize_mcp_tools_list(server_name: &str, payload: &serde_json::Value) -> Vec<McpToolSchema> {
    let arr = payload
        .pointer("/result/tools")
        .or_else(|| payload.get("tools"))
        .and_then(|v| v.as_array());
    let Some(items) = arr else {
        return Vec::new();
    };
    let source = format!("mcp:{server_name}");
    items
        .iter()
        .filter_map(|item| {
            let name = item.get("name")?.as_str()?.trim();
            if name.is_empty() {
                return None;
            }
            let description = item
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let input_schema = item
                .get("inputSchema")
                .or_else(|| item.get("input_schema"))
                .cloned()
                .unwrap_or_else(|| serde_json::json!({ "type": "object", "properties": {} }));
            Some(McpToolSchema {
                server: server_name.to_string(),
                name: name.to_string(),
                description,
                input_schema,
                source: source.clone(),
            })
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookDef {
    pub event: String, // SessionStart | PreInvocation | PreToolUse | PostToolUse | Stop
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomizationsSnapshot {
    pub rules: Vec<DiscoveredRule>,
    pub total_rule_tokens: usize,
    pub rules_budget_tokens: usize,
    pub skills: Vec<DiscoveredSkill>,
    pub plugins: Vec<PluginEntry>,
    pub agents: Vec<CustomAgentDef>,
    pub mcp_servers: Vec<McpServerConfig>,
    pub hooks: Vec<HookDef>,
}

/// Discovers `AGENTS.md`, `GEMINI.md`, `.crenel/rules/*.md`, and `.agents/rules/*.md`
/// with path deduplication, 24 KB per-file cap, and 20k-token aggregate budget.
pub fn discover_rules(workspace_root: &Path, global_dir: &Path) -> (Vec<DiscoveredRule>, usize) {
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut out = Vec::new();
    let mut running_tokens = 0usize;

    let mut candidates: Vec<(PathBuf, &str)> = Vec::new();
    for name in ["AGENTS.md", "GEMINI.md"] {
        candidates.push((workspace_root.join(name), "workspace"));
    }
    for sub in [".crenel/rules", ".agents/rules"] {
        let dir = workspace_root.join(sub);
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten() {
                if e.path().extension().and_then(|x| x.to_str()) == Some("md") {
                    candidates.push((e.path(), "workspace"));
                }
            }
        }
    }
    let g_rules = global_dir.join("rules");
    if let Ok(rd) = fs::read_dir(g_rules) {
        for e in rd.flatten() {
            if e.path().extension().and_then(|x| x.to_str()) == Some("md") {
                candidates.push((e.path(), "global"));
            }
        }
    }

    for (path, scope) in candidates {
        if !path.exists() {
            continue;
        }
        let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
        if !seen.insert(canon.clone()) {
            continue;
        }
        let raw = fs::read_to_string(&canon).unwrap_or_default();
        let bytes = raw.len();
        let truncated = bytes > RULE_MAX_BYTES;
        let capped = if truncated {
            let mut end = RULE_MAX_BYTES.min(raw.len());
            while end > 0 && !raw.is_char_boundary(end) {
                end -= 1;
            }
            raw[..end].to_string()
        } else {
            raw
        };
        let est_tokens = (capped.len() / 4).max(1);
        let demoted = running_tokens + est_tokens > TOTAL_RULES_TOKEN_BUDGET;
        if !demoted {
            running_tokens += est_tokens;
        }
        out.push(DiscoveredRule {
            path: canon.display().to_string(),
            scope: scope.to_string(),
            bytes,
            est_tokens,
            truncated,
            demoted_to_pointer: demoted,
            preview: capped.chars().take(180).collect(),
        });
    }

    (out, running_tokens)
}

/// Progressive-disclosure Skills discovery: reads only `name` & `description` from frontmatter.
pub fn discover_skills(workspace_root: &Path, global_dir: &Path) -> Vec<DiscoveredSkill> {
    let mut skills = Vec::new();
    let dirs = [
        (workspace_root.join(".crenel/skills"), "workspace"),
        (workspace_root.join(".agents/skills"), "workspace"),
        (global_dir.join("skills"), "global"),
    ];
    for (dir, scope) in dirs {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let md = e.path().join("SKILL.md");
            if !md.exists() {
                continue;
            }
            let text = fs::read_to_string(&md).unwrap_or_default();
            let (name, desc) = parse_skill_frontmatter(&text, &e.file_name().to_string_lossy());
            skills.push(DiscoveredSkill {
                name,
                description: desc,
                path: md.display().to_string(),
                scope: scope.to_string(),
            });
        }
    }
    skills
}

fn parse_skill_frontmatter(text: &str, fallback_name: &str) -> (String, String) {
    let mut name = fallback_name.to_string();
    let mut desc = "Reusable workflow playbook".to_string();
    if let Some(rest) = text.strip_prefix("---") {
        if let Some((fm, _)) = rest.split_once("---") {
            for line in fm.lines() {
                let l = line.trim();
                if let Some(v) = l.strip_prefix("name:") {
                    name = v.trim().trim_matches('"').to_string();
                } else if let Some(v) = l.strip_prefix("description:") {
                    desc = v.trim().trim_matches('"').to_string();
                }
            }
        }
    }
    (name, desc)
}

pub fn create_skill_file(
    workspace_root: &Path,
    name: &str,
    description: &str,
    instructions: &str,
) -> std::io::Result<DiscoveredSkill> {
    let slug: String = name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
        .collect();
    let safe_slug = if slug.trim_matches('-').is_empty() {
        format!("skill-{}", &Uuid::new_v4().to_string()[..8])
    } else {
        slug.trim_matches('-').to_string()
    };
    let safe_desc = description
        .replace(['\r', '\n'], " ")
        .replace('"', "'")
        .trim()
        .to_string();
    let dir = workspace_root.join(".crenel/skills").join(&safe_slug);
    fs::create_dir_all(&dir)?;
    let path = dir.join("SKILL.md");
    let body = format!(
        "---\nname: {safe_slug}\ndescription: \"{safe_desc}\"\n---\n\n# {}\n\n{instructions}\n",
        name.replace(['\r', '\n'], " ").trim()
    );
    fs::write(&path, body)?;
    Ok(DiscoveredSkill {
        name: safe_slug,
        description: safe_desc,
        path: path.display().to_string(),
        scope: "workspace".into(),
    })
}

pub fn default_plugins() -> Vec<PluginEntry> {
    vec![
        PluginEntry {
            id: "crenel-core-files".into(),
            name: "Core Files & Git".into(),
            description: "Workspace tree, Git diffs, and sandboxed file editing.".into(),
            enabled: true,
            kind: "builtin".into(),
        },
        PluginEntry {
            id: "crenel-browser-panel".into(),
            name: "Browser Preview".into(),
            description: "Controlled browser viewport with JS policy toggle.".into(),
            enabled: true,
            kind: "builtin".into(),
        },
        PluginEntry {
            id: "crenel-dlp-guard".into(),
            name: "Pre-Send Secret DLP".into(),
            description: "Masks API keys, JWTs & private keys before cloud LLM calls.".into(),
            enabled: true,
            kind: "builtin".into(),
        },
    ]
}

pub fn load_json_or<T: serde::de::DeserializeOwned>(path: &Path, default: T) -> T {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(default)
}

pub fn save_json<T: Serialize>(path: &Path, value: &T) {
    if let Some(p) = path.parent() {
        let _ = fs::create_dir_all(p);
    }
    if let Ok(raw) = serde_json::to_string_pretty(value) {
        let _ = fs::write(path, raw);
    }
}

pub fn new_agent(name: &str, role: &str, model_hint: &str, system_prompt: &str) -> CustomAgentDef {
    CustomAgentDef {
        id: Uuid::new_v4().to_string(),
        name: name.trim().to_string(),
        role: role.trim().to_string(),
        model_hint: model_hint.trim().to_string(),
        system_prompt: system_prompt.trim().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_frontmatter_and_rule_budget_work() {
        let tmp = std::env::temp_dir().join(format!("crenel-custom-{}", Uuid::new_v4()));
        let ws = tmp.join("ws");
        let gl = tmp.join("global");
        fs::create_dir_all(&gl).unwrap();

        let skill = create_skill_file(&ws, "Code Audit", "Audit code safely", "Check edge cases.")
            .expect("create skill");
        let found = discover_skills(&ws, &gl);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, skill.name);
        assert_eq!(found[0].description, "Audit code safely");

        // Rule > 24KB gets capped
        let big = "x".repeat(30_000);
        fs::write(ws.join("AGENTS.md"), big).unwrap();
        let (rules, total_tok) = discover_rules(&ws, &gl);
        assert_eq!(rules.len(), 1);
        assert!(rules[0].truncated);
        assert!(total_tok <= TOTAL_RULES_TOKEN_BUDGET);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn normalizes_mcp_tools_list_payload() {
        let rpc = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": {
                "tools": [
                    {
                        "name": "scan_headers",
                        "description": "Inspect HTTP security headers",
                        "inputSchema": {
                            "type": "object",
                            "properties": { "url": { "type": "string" } },
                            "required": ["url"]
                        }
                    },
                    { "name": "" }
                ]
            }
        });
        let tools = normalize_mcp_tools_list("sec-mcp", &rpc);
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].server, "sec-mcp");
        assert_eq!(tools[0].name, "scan_headers");
        assert_eq!(tools[0].source, "mcp:sec-mcp");
        assert_eq!(tools[0].input_schema["required"][0], "url");
    }
}
