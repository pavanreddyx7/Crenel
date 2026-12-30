use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::path::PathBuf;

pub const APP_NAME: &str = "crenel";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_DAEMON_ADDR: &str = "127.0.0.1:47821";

/// Built-in & custom LLM providers (BYOK — zero vendor lock-in).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderId {
    Openai,
    Anthropic,
    Gemini,
    Deepseek,
    Openrouter,
    Ollama,
    Custom,
}

impl ProviderId {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Openai => "openai",
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
            Self::Deepseek => "deepseek",
            Self::Openrouter => "openrouter",
            Self::Ollama => "ollama",
            Self::Custom => "custom",
        }
    }

    pub fn from_str_lossy(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "openai" | "codex" => Some(Self::Openai),
            "anthropic" | "claude" => Some(Self::Anthropic),
            "gemini" | "google" => Some(Self::Gemini),
            "deepseek" => Some(Self::Deepseek),
            "openrouter" => Some(Self::Openrouter),
            "ollama" | "local" => Some(Self::Ollama),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    pub fn is_local(&self) -> bool {
        matches!(self, Self::Ollama)
    }

    pub fn default_base_url(&self) -> &'static str {
        match self {
            Self::Openai => "https://api.openai.com/v1",
            Self::Anthropic => "https://api.anthropic.com/v1",
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            Self::Deepseek => "https://api.deepseek.com/v1",
            Self::Openrouter => "https://openrouter.ai/api/v1",
            Self::Ollama => "http://127.0.0.1:11434",
            Self::Custom => "http://127.0.0.1:1234/v1",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Openai => "OpenAI / Codex",
            Self::Anthropic => "Anthropic Claude",
            Self::Gemini => "Google Gemini",
            Self::Deepseek => "DeepSeek",
            Self::Openrouter => "OpenRouter",
            Self::Ollama => "Ollama (Local)",
            Self::Custom => "Custom OpenAI-Compatible",
        }
    }

    pub fn all() -> [ProviderId; 7] {
        [
            Self::Openai,
            Self::Anthropic,
            Self::Gemini,
            Self::Deepseek,
            Self::Openrouter,
            Self::Ollama,
            Self::Custom,
        ]
    }
}

/// Unified reasoning/effort depth knob mapped per provider.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum EffortLevel {
    Off,
    Low,
    #[default]
    Medium,
    High,
    Extra,
}

impl EffortLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Extra => "extra",
        }
    }

    pub fn thinking_budget_tokens(self) -> Option<u32> {
        match self {
            Self::Off => None,
            Self::Low => Some(1024),
            Self::Medium => Some(4096),
            Self::High => Some(12288),
            Self::Extra => Some(24576),
        }
    }
}

/// Non-secret provider configuration persisted on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub id: ProviderId,
    pub display_name: String,
    pub base_url: String,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    pub enabled: bool,
    pub has_key: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_preview: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_checked_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_latency_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    #[serde(default)]
    pub discovered_models: Vec<String>,
}

impl ProviderConfig {
    pub fn default_for(id: ProviderId) -> Self {
        Self {
            display_name: id.display_name().to_string(),
            base_url: id.default_base_url().to_string(),
            headers: HashMap::new(),
            enabled: true,
            has_key: false,
            key_preview: None,
            last_checked_at: None,
            last_latency_ms: None,
            last_error: None,
            discovered_models: Vec::new(),
            id,
        }
    }
}

/// Global user preferences persisted in `~/.config/crenel/settings.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: String,              // dark | light | system
    pub interface_layout: String,   // engineering | knowledge
    pub conversation_width: String, // compact | default | wide
    pub default_provider: ProviderId,
    pub default_model: String,
    pub default_effort: EffortLevel,
    pub dlp_enabled: bool,
    pub local_only: bool,
    pub fallback_chain: Vec<ProviderId>,
    pub daily_budget_warn_usd: f64,
    pub daily_budget_cap_usd: f64,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            interface_layout: "engineering".into(),
            conversation_width: "default".into(),
            default_provider: ProviderId::Ollama,
            default_model: "llama3.2".into(),
            default_effort: EffortLevel::Medium,
            dlp_enabled: true,
            local_only: false,
            fallback_chain: vec![
                ProviderId::Anthropic,
                ProviderId::Openai,
                ProviderId::Gemini,
                ProviderId::Deepseek,
                ProviderId::Openrouter,
                ProviderId::Ollama,
            ],
            daily_budget_warn_usd: 5.0,
            daily_budget_cap_usd: 20.0,
        }
    }
}

/// XDG-compliant directory layout for Crenel on Linux.
#[derive(Debug, Clone)]
pub struct CrenelPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub runtime_dir: PathBuf,
}

impl CrenelPaths {
    pub fn resolve() -> Self {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let cfg = env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));
        let data = env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"));
        let cache = env::var_os("XDG_CACHE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".cache"));
        let run = env::var_os("XDG_RUNTIME_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| cache.join("run"));

        Self {
            config_dir: cfg.join(APP_NAME),
            data_dir: data.join(APP_NAME),
            cache_dir: cache.join(APP_NAME),
            runtime_dir: run.join(APP_NAME),
        }
    }

    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            config_dir: root.join("config"),
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
            runtime_dir: root.join("run"),
        }
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for d in [&self.config_dir, &self.data_dir, &self.cache_dir, &self.runtime_dir] {
            std::fs::create_dir_all(d)?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.config_dir, std::fs::Permissions::from_mode(0o700));
            let _ = std::fs::set_permissions(&self.runtime_dir, std::fs::Permissions::from_mode(0o700));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_id_parsing_handles_aliases() {
        assert_eq!(ProviderId::from_str_lossy("codex"), Some(ProviderId::Openai));
        assert_eq!(ProviderId::from_str_lossy("claude"), Some(ProviderId::Anthropic));
        assert_eq!(ProviderId::from_str_lossy("local"), Some(ProviderId::Ollama));
        assert!(ProviderId::Ollama.is_local());
        assert!(!ProviderId::Openai.is_local());
    }
}
