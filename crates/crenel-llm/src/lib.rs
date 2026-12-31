use std::collections::HashMap;
use std::time::Instant;

use crenel_core::{EffortLevel, ProviderConfig, ProviderId};
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use thiserror::Error;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use zeroize::Zeroizing;

pub mod pricing;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String, // system | user | assistant
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thought: Option<String>,
}

/// JSON Schema definition for a callable tool (used by native provider tool-calling).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSchema {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// Normalized structured tool call emitted by any LLM provider.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolCallRequest {
    pub id: String,
    pub name: String,
    pub arguments_json: String,
}

/// Extended chat message supporting `system | user | assistant | tool` turns
/// for native multi-provider tool-calling loops.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolChatMessage {
    pub role: String, // system | user | assistant | tool
    pub content: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCallRequest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
}

impl ToolChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".into(),
            content: content.into(),
            tool_calls: Vec::new(),
            tool_call_id: None,
            tool_name: None,
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".into(),
            content: content.into(),
            tool_calls: Vec::new(),
            tool_call_id: None,
            tool_name: None,
        }
    }

    pub fn assistant(content: impl Into<String>, tool_calls: Vec<ToolCallRequest>) -> Self {
        Self {
            role: "assistant".into(),
            content: content.into(),
            tool_calls,
            tool_call_id: None,
            tool_name: None,
        }
    }

    pub fn tool_result(
        tool_call_id: impl Into<String>,
        tool_name: impl Into<String>,
        content: impl Into<String>,
    ) -> Self {
        Self {
            role: "tool".into(),
            content: content.into(),
            tool_calls: Vec::new(),
            tool_call_id: Some(tool_call_id.into()),
            tool_name: Some(tool_name.into()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedChatRequest {
    pub provider_id: ProviderId,
    pub model: String,
    pub effort: EffortLevel,
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
}

/// Extended chat request supporting native structured `tools`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolChatRequest {
    pub provider_id: ProviderId,
    pub model: String,
    pub effort: EffortLevel,
    pub messages: Vec<ToolChatMessage>,
    #[serde(default)]
    pub tools: Vec<ToolSchema>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UnifiedStreamEvent {
    ThoughtDelta { delta: String },
    TextDelta { delta: String },
    Usage {
        input_tokens: u64,
        output_tokens: u64,
        estimated_cost_usd: f64,
    },
    Finish { reason: String },
    Error { code: String, message: String },
}

/// Extended streaming event enum including native `ToolCall` per Stage 4 §3.4.
/// Kept separate from `UnifiedStreamEvent` so `creneld/src/main.rs` (owned by Team Lead)
/// continues to compile without modification until PR integration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolStreamEvent {
    ThoughtDelta { delta: String },
    TextDelta { delta: String },
    ToolCall {
        id: String,
        name: String,
        arguments_json: String,
    },
    Usage {
        input_tokens: u64,
        output_tokens: u64,
        estimated_cost_usd: f64,
    },
    Finish { reason: String },
    Error { code: String, message: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestConnectionResult {
    pub ok: bool,
    pub latency_ms: u64,
    pub models: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Error)]
pub enum LlmError {
    #[error("Authentication failed (HTTP 401): {0}")]
    AuthFailed(String),
    #[error("Rate limited (HTTP 429): {0}")]
    RateLimited(String),
    #[error("Missing API key for provider {0}")]
    MissingKey(String),
    #[error("Network / provider error: {0}")]
    Network(String),
    #[error("HTTP {status}: {body}")]
    Http { status: u16, body: String },
    #[error("Cancelled")]
    Cancelled,
}

impl LlmError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::AuthFailed(_) => "auth_failed",
            Self::RateLimited(_) => "rate_limited",
            Self::MissingKey(_) => "missing_key",
            Self::Network(_) => "network_error",
            Self::Http { .. } => "http_error",
            Self::Cancelled => "cancelled",
        }
    }
}

fn map_http_error(status: u16, body: String) -> LlmError {
    match status {
        401 | 403 => LlmError::AuthFailed(body),
        429 => LlmError::RateLimited(body),
        _ => LlmError::Http { status, body },
    }
}

fn apply_custom_headers(
    mut req: reqwest::RequestBuilder,
    headers: &HashMap<String, String>,
) -> reqwest::RequestBuilder {
    for (k, v) in headers {
        if !k.trim().is_empty() && !v.trim().is_empty() {
            req = req.header(k.trim(), v.trim());
        }
    }
    req
}

/// Tests provider connectivity + discovers available models without wasting tokens.
pub async fn test_provider(
    client: &Client,
    cfg: &ProviderConfig,
    api_key: Option<Zeroizing<String>>,
) -> TestConnectionResult {
    let t0 = Instant::now();
    let base = cfg.base_url.trim_end_matches('/');

    let res = match cfg.id {
        ProviderId::Ollama => {
            let url = format!("{base}/api/tags");
            apply_custom_headers(client.get(&url), &cfg.headers)
                .timeout(std::time::Duration::from_secs(6))
                .send()
                .await
        }
        ProviderId::Gemini => {
            let Some(key) = api_key else {
                return TestConnectionResult {
                    ok: false,
                    latency_ms: 0,
                    models: vec![],
                    error: Some("No Gemini API key configured in vault".into()),
                };
            };
            let url = format!("{base}/models");
            apply_custom_headers(
                client.get(&url).header("x-goog-api-key", key.trim()),
                &cfg.headers,
            )
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await
        }
        ProviderId::Anthropic => {
            let Some(key) = api_key else {
                return TestConnectionResult {
                    ok: false,
                    latency_ms: 0,
                    models: vec![],
                    error: Some("No Anthropic API key configured in vault".into()),
                };
            };
            let url = format!("{base}/models");
            apply_custom_headers(
                client
                    .get(&url)
                    .header("x-api-key", key.trim())
                    .header("anthropic-version", "2023-06-01"),
                &cfg.headers,
            )
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await
        }
        ProviderId::Openai
        | ProviderId::Deepseek
        | ProviderId::Openrouter
        | ProviderId::Custom => {
            let url = format!("{base}/models");
            let mut rb = client.get(&url);
            if let Some(key) = api_key {
                if !key.trim().is_empty() {
                    rb = rb.bearer_auth(key.trim());
                }
            }
            if cfg.id == ProviderId::Openrouter {
                rb = rb
                    .header("HTTP-Referer", "https://crenel.local")
                    .header("X-Title", "Crenel Desktop");
            }
            apply_custom_headers(rb, &cfg.headers)
                .timeout(std::time::Duration::from_secs(8))
                .send()
                .await
        }
    };

    let latency_ms = t0.elapsed().as_millis() as u64;
    match res {
        Ok(resp) if resp.status().is_success() => {
            let body: serde_json::Value = resp.json().await.unwrap_or(json!({}));
            let models = extract_models_list(&cfg.id, &body);
            TestConnectionResult {
                ok: true,
                latency_ms,
                models,
                error: None,
            }
        }
        Ok(resp) => {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            TestConnectionResult {
                ok: false,
                latency_ms,
                models: vec![],
                error: Some(format!("HTTP {status}: {}", truncate(&body, 220))),
            }
        }
        Err(err) => TestConnectionResult {
            ok: false,
            latency_ms,
            models: vec![],
            error: Some(err.to_string()),
        },
    }
}

fn extract_models_list(provider: &ProviderId, body: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    match provider {
        ProviderId::Ollama => {
            if let Some(arr) = body.get("models").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                        out.push(name.to_string());
                    }
                }
            }
        }
        ProviderId::Gemini => {
            if let Some(arr) = body.get("models").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                        out.push(name.trim_start_matches("models/").to_string());
                    }
                }
            }
        }
        _ => {
            if let Some(arr) = body.get("data").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                        out.push(id.to_string());
                    }
                }
            }
        }
    }
    out.truncate(80);
    out
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect::<String>() + "…"
    }
}

/// Streams a chat turn through the normalized provider adapter into `tx`.
pub async fn stream_chat(
    client: &Client,
    cfg: &ProviderConfig,
    api_key: Option<Zeroizing<String>>,
    req: UnifiedChatRequest,
    tx: mpsc::Sender<UnifiedStreamEvent>,
    cancel: CancellationToken,
) {
    let result = match cfg.id {
        ProviderId::Anthropic => stream_anthropic(client, cfg, api_key, &req, &tx, &cancel).await,
        ProviderId::Gemini => stream_gemini(client, cfg, api_key, &req, &tx, &cancel).await,
        ProviderId::Ollama => stream_ollama(client, cfg, &req, &tx, &cancel).await,
        ProviderId::Openai
        | ProviderId::Deepseek
        | ProviderId::Openrouter
        | ProviderId::Custom => stream_openai_compat(client, cfg, api_key, &req, &tx, &cancel).await,
    };

    if let Err(err) = result {
        if !matches!(err, LlmError::Cancelled) {
            let _ = tx
                .send(UnifiedStreamEvent::Error {
                    code: err.code().to_string(),
                    message: err.to_string(),
                })
                .await;
        }
    }
}

async fn stream_openai_compat(
    client: &Client,
    cfg: &ProviderConfig,
    api_key: Option<Zeroizing<String>>,
    req: &UnifiedChatRequest,
    tx: &mpsc::Sender<UnifiedStreamEvent>,
    cancel: &CancellationToken,
) -> Result<(), LlmError> {
    if matches!(cfg.id, ProviderId::Openai | ProviderId::Deepseek | ProviderId::Openrouter)
        && api_key.as_ref().map(|k| k.trim().is_empty()).unwrap_or(true)
    {
        return Err(LlmError::MissingKey(cfg.display_name.clone()));
    }

    let url = format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'));
    // Strip `thought` / `reasoning_content` on outbound turns (critical for DeepSeek R1!).
    let messages: Vec<serde_json::Value> = req
        .messages
        .iter()
        .map(|m| json!({ "role": m.role, "content": m.content }))
        .collect();

    let mut body = json!({
        "model": req.model,
        "messages": messages,
        "stream": true,
        "stream_options": { "include_usage": true }
    });
    if let Some(max_tok) = req.max_tokens {
        body["max_tokens"] = json!(max_tok);
    }
    if cfg.id == ProviderId::Openai && req.effort != EffortLevel::Off {
        if req.model.starts_with('o') || req.model.contains("codex") {
            let effort = match req.effort {
                EffortLevel::Low => "low",
                EffortLevel::Medium => "medium",
                EffortLevel::High | EffortLevel::Extra => "high",
                EffortLevel::Off => "low",
            };
            body["reasoning_effort"] = json!(effort);
        }
    }

    let mut rb = client.post(&url).json(&body);
    if let Some(key) = api_key {
        if !key.trim().is_empty() {
            rb = rb.bearer_auth(key.trim());
        }
    }
    if cfg.id == ProviderId::Openrouter {
        rb = rb
            .header("HTTP-Referer", "https://crenel.local")
            .header("X-Title", "Crenel Desktop");
    }
    let resp = apply_custom_headers(rb, &cfg.headers)
        .send()
        .await
        .map_err(|e| LlmError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        return Err(map_http_error(status, truncate(&text, 400)));
    }

    let mut stream = resp.bytes_stream();
    let mut buf = String::new();
    let mut est_out = 0u64;
    let est_in = req
        .messages
        .iter()
        .map(|m| (m.content.len() as u64) / 4)
        .sum::<u64>()
        .max(1);
    let mut saw_usage = false;

    let mut finished_done = false;
    'outer: loop {
        tokio::select! {
            _ = cancel.cancelled() => return Err(LlmError::Cancelled),
            next = stream.next() => {
                let Some(chunk) = next else { break };
                let bytes = chunk.map_err(|e| LlmError::Network(e.to_string()))?;
                buf.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(pos) = buf.find('\n') {
                    let line = buf[..pos].trim().to_string();
                    buf.drain(..=pos);
                    if !line.starts_with("data:") { continue; }
                    let data = line[5..].trim();
                    if data == "[DONE]" {
                        finished_done = true;
                        break 'outer;
                    }
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                        if let Some(choice) = v.get("choices").and_then(|c| c.get(0)) {
                            if let Some(delta) = choice.get("delta") {
                                if let Some(rc) = delta
                                    .get("reasoning_content")
                                    .or_else(|| delta.get("reasoning"))
                                    .and_then(|x| x.as_str())
                                {
                                    if !rc.is_empty() {
                                        let _ = tx.send(UnifiedStreamEvent::ThoughtDelta { delta: rc.into() }).await;
                                    }
                                }
                                if let Some(ct) = delta.get("content").and_then(|x| x.as_str()) {
                                    if !ct.is_empty() {
                                        est_out += (ct.len() as u64).max(1) / 4 + 1;
                                        let _ = tx.send(UnifiedStreamEvent::TextDelta { delta: ct.into() }).await;
                                    }
                                }
                            }
                        }
                        if let Some(u) = v.get("usage") {
                            let inp = u.get("prompt_tokens").and_then(|x| x.as_u64()).unwrap_or(est_in);
                            let out = u.get("completion_tokens").and_then(|x| x.as_u64()).unwrap_or(est_out);
                            let cost = pricing::estimate_cost_usd(cfg.id.as_str(), &req.model, inp, out);
                            saw_usage = true;
                            let _ = tx.send(UnifiedStreamEvent::Usage {
                                input_tokens: inp,
                                output_tokens: out,
                                estimated_cost_usd: cost,
                            }).await;
                        }
                    }
                }
            }
        }
    }

    if !saw_usage && (finished_done || est_out > 0) {
        let cost = pricing::estimate_cost_usd(cfg.id.as_str(), &req.model, est_in, est_out);
        let _ = tx
            .send(UnifiedStreamEvent::Usage {
                input_tokens: est_in,
                output_tokens: est_out,
                estimated_cost_usd: cost,
            })
            .await;
    }
    let _ = tx
        .send(UnifiedStreamEvent::Finish {
            reason: "stop".into(),
        })
        .await;
    Ok(())
}

async fn stream_anthropic(
    client: &Client,
    cfg: &ProviderConfig,
    api_key: Option<Zeroizing<String>>,
    req: &UnifiedChatRequest,
    tx: &mpsc::Sender<UnifiedStreamEvent>,
    cancel: &CancellationToken,
) -> Result<(), LlmError> {
    let Some(key) = api_key.filter(|k| !k.trim().is_empty()) else {
        return Err(LlmError::MissingKey(cfg.display_name.clone()));
    };

    let system: String = req
        .messages
        .iter()
        .filter(|m| m.role == "system")
        .map(|m| m.content.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    let msgs: Vec<serde_json::Value> = req
        .messages
        .iter()
        .filter(|m| m.role != "system")
        .map(|m| json!({ "role": m.role, "content": m.content }))
        .collect();

    let max_tokens = req.max_tokens.unwrap_or(4096);
    let mut body = json!({
        "model": req.model,
        "max_tokens": max_tokens,
        "messages": msgs,
        "stream": true
    });
    if !system.is_empty() {
        body["system"] = json!(system);
    }
    if let Some(budget) = req.effort.thinking_budget_tokens() {
        if max_tokens > 1024
            && (req.model.contains("sonnet-4")
                || req.model.contains("3-7")
                || req.model.contains("opus-4"))
        {
            let safe_budget = budget.min(max_tokens.saturating_sub(512)).max(1024);
            body["thinking"] = json!({ "type": "enabled", "budget_tokens": safe_budget });
        }
    }

    let url = format!("{}/messages", cfg.base_url.trim_end_matches('/'));
    let resp = apply_custom_headers(
        client
            .post(&url)
            .header("x-api-key", key.trim())
            .header("anthropic-version", "2023-06-01")
            .json(&body),
        &cfg.headers,
    )
    .send()
    .await
    .map_err(|e| LlmError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        return Err(map_http_error(status, truncate(&text, 400)));
    }

    let mut stream = resp.bytes_stream();
    let mut buf = String::new();
    let mut inp = 0u64;
    let mut out = 0u64;

    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Err(LlmError::Cancelled),
            next = stream.next() => {
                let Some(chunk) = next else { break };
                let bytes = chunk.map_err(|e| LlmError::Network(e.to_string()))?;
                buf.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(pos) = buf.find('\n') {
                    let line = buf[..pos].trim().to_string();
                    buf.drain(..=pos);
                    if !line.starts_with("data:") { continue; }
                    let data = line[5..].trim();
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                        match v.get("type").and_then(|t| t.as_str()).unwrap_or("") {
                            "message_start" => {
                                inp = v.pointer("/message/usage/input_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
                            }
                            "content_block_delta" => {
                                if let Some(d) = v.get("delta") {
                                    if let Some(t) = d.get("thinking").and_then(|x| x.as_str()) {
                                        let _ = tx.send(UnifiedStreamEvent::ThoughtDelta { delta: t.into() }).await;
                                    }
                                    if let Some(t) = d.get("text").and_then(|x| x.as_str()) {
                                        let _ = tx.send(UnifiedStreamEvent::TextDelta { delta: t.into() }).await;
                                    }
                                }
                            }
                            "message_delta" => {
                                out = v.pointer("/usage/output_tokens").and_then(|x| x.as_u64()).unwrap_or(out);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    let cost = pricing::estimate_cost_usd(cfg.id.as_str(), &req.model, inp, out);
    let _ = tx
        .send(UnifiedStreamEvent::Usage {
            input_tokens: inp,
            output_tokens: out,
            estimated_cost_usd: cost,
        })
        .await;
    let _ = tx
        .send(UnifiedStreamEvent::Finish {
            reason: "stop".into(),
        })
        .await;
    Ok(())
}

async fn stream_gemini(
    client: &Client,
    cfg: &ProviderConfig,
    api_key: Option<Zeroizing<String>>,
    req: &UnifiedChatRequest,
    tx: &mpsc::Sender<UnifiedStreamEvent>,
    cancel: &CancellationToken,
) -> Result<(), LlmError> {
    let Some(key) = api_key.filter(|k| !k.trim().is_empty()) else {
        return Err(LlmError::MissingKey(cfg.display_name.clone()));
    };

    let system: String = req
        .messages
        .iter()
        .filter(|m| m.role == "system")
        .map(|m| m.content.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");

    let contents: Vec<serde_json::Value> = req
        .messages
        .iter()
        .filter(|m| m.role != "system")
        .map(|m| {
            let role = if m.role == "assistant" { "model" } else { "user" };
            json!({ "role": role, "parts": [{ "text": m.content }] })
        })
        .collect();

    let mut body = json!({ "contents": contents });
    if !system.is_empty() {
        body["systemInstruction"] = json!({ "parts": [{ "text": system }] });
    }
    let mut gen_cfg = serde_json::Map::new();
    if let Some(max_tok) = req.max_tokens {
        gen_cfg.insert("maxOutputTokens".into(), json!(max_tok));
    }
    if let Some(budget) = req.effort.thinking_budget_tokens() {
        if req.model.contains("2.5") {
            gen_cfg.insert("thinkingConfig".into(), json!({ "thinkingBudget": budget }));
        }
    }
    if !gen_cfg.is_empty() {
        body["generationConfig"] = serde_json::Value::Object(gen_cfg);
    }

    let url = format!(
        "{}/models/{}:streamGenerateContent?alt=sse",
        cfg.base_url.trim_end_matches('/'),
        req.model
    );
    let resp = apply_custom_headers(
        client
            .post(&url)
            .header("x-goog-api-key", key.trim())
            .json(&body),
        &cfg.headers,
    )
    .send()
    .await
    .map_err(|e| LlmError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        return Err(map_http_error(status, truncate(&text, 400)));
    }

    let mut stream = resp.bytes_stream();
    let mut buf = String::new();
    let mut inp = 0u64;
    let mut out = 0u64;

    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Err(LlmError::Cancelled),
            next = stream.next() => {
                let Some(chunk) = next else { break };
                let bytes = chunk.map_err(|e| LlmError::Network(e.to_string()))?;
                buf.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(pos) = buf.find('\n') {
                    let line = buf[..pos].trim().to_string();
                    buf.drain(..=pos);
                    if !line.starts_with("data:") { continue; }
                    let data = line[5..].trim();
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                        if let Some(parts) = v.pointer("/candidates/0/content/parts").and_then(|p| p.as_array()) {
                            for p in parts {
                                let is_thought = p.get("thought").and_then(|t| t.as_bool()).unwrap_or(false);
                                if let Some(txt) = p.get("text").and_then(|t| t.as_str()) {
                                    if is_thought {
                                        let _ = tx.send(UnifiedStreamEvent::ThoughtDelta { delta: txt.into() }).await;
                                    } else {
                                        let _ = tx.send(UnifiedStreamEvent::TextDelta { delta: txt.into() }).await;
                                    }
                                }
                            }
                        }
                        if let Some(um) = v.get("usageMetadata") {
                            inp = um.get("promptTokenCount").and_then(|x| x.as_u64()).unwrap_or(inp);
                            out = um.get("candidatesTokenCount").and_then(|x| x.as_u64()).unwrap_or(out);
                        }
                    }
                }
            }
        }
    }

    let cost = pricing::estimate_cost_usd(cfg.id.as_str(), &req.model, inp, out);
    let _ = tx
        .send(UnifiedStreamEvent::Usage {
            input_tokens: inp,
            output_tokens: out,
            estimated_cost_usd: cost,
        })
        .await;
    let _ = tx
        .send(UnifiedStreamEvent::Finish {
            reason: "stop".into(),
        })
        .await;
    Ok(())
}

async fn stream_ollama(
    client: &Client,
    cfg: &ProviderConfig,
    req: &UnifiedChatRequest,
    tx: &mpsc::Sender<UnifiedStreamEvent>,
    cancel: &CancellationToken,
) -> Result<(), LlmError> {
    let url = format!("{}/api/chat", cfg.base_url.trim_end_matches('/'));
    let messages: Vec<serde_json::Value> = req
        .messages
        .iter()
        .map(|m| json!({ "role": m.role, "content": m.content }))
        .collect();
    let body = json!({
        "model": req.model,
        "messages": messages,
        "stream": true
    });
    let resp = apply_custom_headers(client.post(&url).json(&body), &cfg.headers)
        .send()
        .await
        .map_err(|e| LlmError::Network(format!("Ollama unreachable at {url}: {e}")))?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        return Err(map_http_error(status, truncate(&text, 300)));
    }

    let mut stream = resp.bytes_stream();
    let mut buf = String::new();
    let mut inp = 0u64;
    let mut out = 0u64;

    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Err(LlmError::Cancelled),
            next = stream.next() => {
                let Some(chunk) = next else { break };
                let bytes = chunk.map_err(|e| LlmError::Network(e.to_string()))?;
                buf.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(pos) = buf.find('\n') {
                    let line = buf[..pos].trim().to_string();
                    buf.drain(..=pos);
                    if line.is_empty() { continue; }
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                        if let Some(th) = v.pointer("/message/thinking").and_then(|x| x.as_str()) {
                            if !th.is_empty() {
                                let _ = tx.send(UnifiedStreamEvent::ThoughtDelta { delta: th.into() }).await;
                            }
                        }
                        if let Some(ct) = v.pointer("/message/content").and_then(|x| x.as_str()) {
                            if !ct.is_empty() {
                                let _ = tx.send(UnifiedStreamEvent::TextDelta { delta: ct.into() }).await;
                            }
                        }
                        if v.get("done").and_then(|x| x.as_bool()).unwrap_or(false) {
                            inp = v.get("prompt_eval_count").and_then(|x| x.as_u64()).unwrap_or(0);
                            out = v.get("eval_count").and_then(|x| x.as_u64()).unwrap_or(0);
                        }
                    }
                }
            }
        }
    }

    let _ = tx
        .send(UnifiedStreamEvent::Usage {
            input_tokens: inp,
            output_tokens: out,
            estimated_cost_usd: 0.0,
        })
        .await;
    let _ = tx
        .send(UnifiedStreamEvent::Finish {
            reason: "stop".into(),
        })
        .await;
    Ok(())
}

/// Pure parser: extracts incremental OpenAI / OpenRouter / DeepSeek / Custom
/// `choices[0].delta.tool_calls` fragments and merges them by `index` into `acc`.
pub fn accumulate_openai_tool_call_delta(
    v: &serde_json::Value,
    acc: &mut std::collections::BTreeMap<usize, ToolCallRequest>,
) {
    let Some(arr) = v
        .pointer("/choices/0/delta/tool_calls")
        .and_then(|x| x.as_array())
    else {
        return;
    };
    for item in arr {
        let idx = item.get("index").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        let entry = acc.entry(idx).or_insert_with(|| ToolCallRequest {
            id: format!("call_{idx}"),
            name: String::new(),
            arguments_json: String::new(),
        });
        if let Some(id) = item.get("id").and_then(|x| x.as_str()) {
            if !id.is_empty() {
                entry.id = id.to_string();
            }
        }
        if let Some(func) = item.get("function") {
            if let Some(n) = func.get("name").and_then(|x| x.as_str()) {
                entry.name.push_str(n);
            }
            if let Some(a) = func.get("arguments").and_then(|x| x.as_str()) {
                entry.arguments_json.push_str(a);
            }
        }
    }
}

/// Pure parser: extracts completed tool calls from a non-streaming OpenAI chat completion JSON.
pub fn parse_openai_tool_calls(v: &serde_json::Value) -> Vec<ToolCallRequest> {
    let mut out = Vec::new();
    let Some(arr) = v
        .pointer("/choices/0/message/tool_calls")
        .and_then(|x| x.as_array())
    else {
        return out;
    };
    for (i, item) in arr.iter().enumerate() {
        let id = item
            .get("id")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("call_{i}"));
        let name = item
            .pointer("/function/name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let arguments_json = match item.pointer("/function/arguments") {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
            None => "{}".into(),
        };
        if !name.is_empty() {
            out.push(ToolCallRequest {
                id,
                name,
                arguments_json,
            });
        }
    }
    out
}

/// Pure parser: extracts Anthropic `tool_use` content blocks from a message JSON.
pub fn parse_anthropic_tool_use(v: &serde_json::Value) -> Vec<ToolCallRequest> {
    let mut out = Vec::new();
    let Some(content) = v.get("content").and_then(|x| x.as_array()) else {
        return out;
    };
    for (i, block) in content.iter().enumerate() {
        if block.get("type").and_then(|x| x.as_str()) != Some("tool_use") {
            continue;
        }
        let id = block
            .get("id")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("toolu_{i}"));
        let name = block
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let arguments_json = block
            .get("input")
            .map(|x| x.to_string())
            .unwrap_or_else(|| "{}".into());
        if !name.is_empty() {
            out.push(ToolCallRequest {
                id,
                name,
                arguments_json,
            });
        }
    }
    out
}

/// Pure parser: extracts Gemini `functionCall` parts from a candidate response JSON.
pub fn parse_gemini_function_calls(v: &serde_json::Value) -> Vec<ToolCallRequest> {
    let mut out = Vec::new();
    let Some(parts) = v
        .pointer("/candidates/0/content/parts")
        .and_then(|x| x.as_array())
    else {
        return out;
    };
    for (i, p) in parts.iter().enumerate() {
        let Some(fc) = p.get("functionCall") else {
            continue;
        };
        let name = fc
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let arguments_json = fc
            .get("args")
            .map(|x| x.to_string())
            .unwrap_or_else(|| "{}".into());
        if !name.is_empty() {
            out.push(ToolCallRequest {
                id: format!("gem_{i}_{name}"),
                name,
                arguments_json,
            });
        }
    }
    out
}

/// Pure parser: extracts Ollama `message.tool_calls` entries from a JSON chunk.
pub fn parse_ollama_tool_calls(v: &serde_json::Value) -> Vec<ToolCallRequest> {
    let mut out = Vec::new();
    let Some(arr) = v
        .pointer("/message/tool_calls")
        .and_then(|x| x.as_array())
    else {
        return out;
    };
    for (i, item) in arr.iter().enumerate() {
        let name = item
            .pointer("/function/name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let arguments_json = match item.pointer("/function/arguments") {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
            None => "{}".into(),
        };
        if !name.is_empty() {
            out.push(ToolCallRequest {
                id: format!("ollama_{i}_{name}"),
                name,
                arguments_json,
            });
        }
    }
    out
}

/// Streams a chat turn with native structured tool-calling across all supported providers.
/// Falls back cleanly to plain text output for models that emit `<tool_call>` tags instead.
pub async fn stream_chat_with_tools(
    client: &Client,
    cfg: &ProviderConfig,
    api_key: Option<Zeroizing<String>>,
    req: ToolChatRequest,
    tx: mpsc::Sender<ToolStreamEvent>,
    cancel: CancellationToken,
) {
    let result = match cfg.id {
        ProviderId::Anthropic => {
            stream_anthropic_tools(client, cfg, api_key, &req, &tx, &cancel).await
        }
        ProviderId::Gemini => stream_gemini_tools(client, cfg, api_key, &req, &tx, &cancel).await,
        ProviderId::Ollama => stream_ollama_tools(client, cfg, &req, &tx, &cancel).await,
        ProviderId::Openai
        | ProviderId::Deepseek
        | ProviderId::Openrouter
        | ProviderId::Custom => {
            stream_openai_compat_tools(client, cfg, api_key, &req, &tx, &cancel).await
        }
    };

    if let Err(err) = result {
        if !matches!(err, LlmError::Cancelled) {
            let _ = tx
                .send(ToolStreamEvent::Error {
                    code: err.code().to_string(),
                    message: err.to_string(),
                })
                .await;
        }
    }
}

async fn stream_openai_compat_tools(
    client: &Client,
    cfg: &ProviderConfig,
    api_key: Option<Zeroizing<String>>,
    req: &ToolChatRequest,
    tx: &mpsc::Sender<ToolStreamEvent>,
    cancel: &CancellationToken,
) -> Result<(), LlmError> {
    if matches!(
        cfg.id,
        ProviderId::Openai | ProviderId::Deepseek | ProviderId::Openrouter
    ) && api_key
        .as_ref()
        .map(|k| k.trim().is_empty())
        .unwrap_or(true)
    {
        return Err(LlmError::MissingKey(cfg.display_name.clone()));
    }

    let url = format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'));
    let messages: Vec<serde_json::Value> = req
        .messages
        .iter()
        .map(|m| {
            if m.role == "tool" {
                json!({
                    "role": "tool",
                    "tool_call_id": m.tool_call_id.clone().unwrap_or_else(|| "call_0".into()),
                    "content": m.content
                })
            } else if m.role == "assistant" && !m.tool_calls.is_empty() {
                let tc: Vec<serde_json::Value> = m
                    .tool_calls
                    .iter()
                    .map(|c| {
                        json!({
                            "id": c.id,
                            "type": "function",
                            "function": {
                                "name": c.name,
                                "arguments": if c.arguments_json.is_empty() { "{}" } else { &c.arguments_json }
                            }
                        })
                    })
                    .collect();
                json!({
                    "role": "assistant",
                    "content": if m.content.is_empty() { serde_json::Value::Null } else { json!(m.content) },
                    "tool_calls": tc
                })
            } else {
                json!({ "role": m.role, "content": m.content })
            }
        })
        .collect();

    let mut body = json!({
        "model": req.model,
        "messages": messages,
        "stream": true,
        "stream_options": { "include_usage": true }
    });
    if !req.tools.is_empty() {
        let tools_json: Vec<serde_json::Value> = req
            .tools
            .iter()
            .map(|t| {
                json!({
                    "type": "function",
                    "function": {
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.parameters
                    }
                })
            })
            .collect();
        body["tools"] = json!(tools_json);
    }
    if let Some(max_tok) = req.max_tokens {
        body["max_tokens"] = json!(max_tok);
    }

    let mut rb = client.post(&url).json(&body);
    if let Some(key) = api_key {
        if !key.trim().is_empty() {
            rb = rb.bearer_auth(key.trim());
        }
    }
    if cfg.id == ProviderId::Openrouter {
        rb = rb
            .header("HTTP-Referer", "https://crenel.local")
            .header("X-Title", "Crenel Desktop");
    }
    let resp = apply_custom_headers(rb, &cfg.headers)
        .send()
        .await
        .map_err(|e| LlmError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        return Err(map_http_error(status, truncate(&text, 400)));
    }

    let mut stream = resp.bytes_stream();
    let mut buf = String::new();
    let mut tc_acc: std::collections::BTreeMap<usize, ToolCallRequest> =
        std::collections::BTreeMap::new();
    let mut est_out = 0u64;
    let est_in = req
        .messages
        .iter()
        .map(|m| (m.content.len() as u64) / 4)
        .sum::<u64>()
        .max(1);
    let mut saw_usage = false;
    let mut finish_reason = "stop".to_string();

    'outer: loop {
        tokio::select! {
            _ = cancel.cancelled() => return Err(LlmError::Cancelled),
            next = stream.next() => {
                let Some(chunk) = next else { break };
                let bytes = chunk.map_err(|e| LlmError::Network(e.to_string()))?;
                buf.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(pos) = buf.find('\n') {
                    let line = buf[..pos].trim().to_string();
                    buf.drain(..=pos);
                    if !line.starts_with("data:") { continue; }
                    let data = line[5..].trim();
                    if data == "[DONE]" { break 'outer; }
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                        accumulate_openai_tool_call_delta(&v, &mut tc_acc);
                        if let Some(choice) = v.get("choices").and_then(|c| c.get(0)) {
                            if let Some(fr) = choice.get("finish_reason").and_then(|x| x.as_str()) {
                                finish_reason = fr.to_string();
                            }
                            if let Some(delta) = choice.get("delta") {
                                if let Some(rc) = delta
                                    .get("reasoning_content")
                                    .or_else(|| delta.get("reasoning"))
                                    .and_then(|x| x.as_str())
                                {
                                    if !rc.is_empty() {
                                        let _ = tx.send(ToolStreamEvent::ThoughtDelta { delta: rc.into() }).await;
                                    }
                                }
                                if let Some(ct) = delta.get("content").and_then(|x| x.as_str()) {
                                    if !ct.is_empty() {
                                        est_out += (ct.len() as u64).max(1) / 4 + 1;
                                        let _ = tx.send(ToolStreamEvent::TextDelta { delta: ct.into() }).await;
                                    }
                                }
                            }
                        }
                        if let Some(u) = v.get("usage") {
                            let inp = u.get("prompt_tokens").and_then(|x| x.as_u64()).unwrap_or(est_in);
                            let out = u.get("completion_tokens").and_then(|x| x.as_u64()).unwrap_or(est_out);
                            let cost = pricing::estimate_cost_usd(cfg.id.as_str(), &req.model, inp, out);
                            saw_usage = true;
                            let _ = tx.send(ToolStreamEvent::Usage {
                                input_tokens: inp,
                                output_tokens: out,
                                estimated_cost_usd: cost,
                            }).await;
                        }
                    }
                }
            }
        }
    }

    for (_, tc) in tc_acc {
        if !tc.name.is_empty() {
            let args = if tc.arguments_json.trim().is_empty() {
                "{}".into()
            } else {
                tc.arguments_json
            };
            let _ = tx
                .send(ToolStreamEvent::ToolCall {
                    id: tc.id,
                    name: tc.name,
                    arguments_json: args,
                })
                .await;
        }
    }
    if !saw_usage {
        let cost = pricing::estimate_cost_usd(cfg.id.as_str(), &req.model, est_in, est_out);
        let _ = tx
            .send(ToolStreamEvent::Usage {
                input_tokens: est_in,
                output_tokens: est_out,
                estimated_cost_usd: cost,
            })
            .await;
    }
    let _ = tx
        .send(ToolStreamEvent::Finish {
            reason: finish_reason,
        })
        .await;
    Ok(())
}

async fn stream_anthropic_tools(
    client: &Client,
    cfg: &ProviderConfig,
    api_key: Option<Zeroizing<String>>,
    req: &ToolChatRequest,
    tx: &mpsc::Sender<ToolStreamEvent>,
    cancel: &CancellationToken,
) -> Result<(), LlmError> {
    let Some(key) = api_key.filter(|k| !k.trim().is_empty()) else {
        return Err(LlmError::MissingKey(cfg.display_name.clone()));
    };

    let system: String = req
        .messages
        .iter()
        .filter(|m| m.role == "system")
        .map(|m| m.content.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");

    let msgs: Vec<serde_json::Value> = req
        .messages
        .iter()
        .filter(|m| m.role != "system")
        .map(|m| {
            if m.role == "tool" {
                json!({
                    "role": "user",
                    "content": [{
                        "type": "tool_result",
                        "tool_use_id": m.tool_call_id.clone().unwrap_or_else(|| "toolu_0".into()),
                        "content": m.content
                    }]
                })
            } else if m.role == "assistant" && !m.tool_calls.is_empty() {
                let mut blocks = Vec::new();
                if !m.content.is_empty() {
                    blocks.push(json!({ "type": "text", "text": m.content }));
                }
                for c in &m.tool_calls {
                    let parsed_input: serde_json::Value =
                        serde_json::from_str(&c.arguments_json).unwrap_or_else(|_| json!({}));
                    blocks.push(json!({
                        "type": "tool_use",
                        "id": c.id,
                        "name": c.name,
                        "input": parsed_input
                    }));
                }
                json!({ "role": "assistant", "content": blocks })
            } else {
                json!({ "role": m.role, "content": m.content })
            }
        })
        .collect();

    let max_tokens = req.max_tokens.unwrap_or(4096);
    let mut body = json!({
        "model": req.model,
        "max_tokens": max_tokens,
        "messages": msgs,
        "stream": true
    });
    if !system.is_empty() {
        body["system"] = json!(system);
    }
    if !req.tools.is_empty() {
        let tools_json: Vec<serde_json::Value> = req
            .tools
            .iter()
            .map(|t| {
                json!({
                    "name": t.name,
                    "description": t.description,
                    "input_schema": t.parameters
                })
            })
            .collect();
        body["tools"] = json!(tools_json);
    }
    if let Some(budget) = req.effort.thinking_budget_tokens() {
        if max_tokens > 1024
            && (req.model.contains("sonnet-4")
                || req.model.contains("3-7")
                || req.model.contains("opus-4"))
        {
            let safe_budget = budget.min(max_tokens.saturating_sub(512)).max(1024);
            body["thinking"] = json!({ "type": "enabled", "budget_tokens": safe_budget });
        }
    }

    let url = format!("{}/messages", cfg.base_url.trim_end_matches('/'));
    let resp = apply_custom_headers(
        client
            .post(&url)
            .header("x-api-key", key.trim())
            .header("anthropic-version", "2023-06-01")
            .json(&body),
        &cfg.headers,
    )
    .send()
    .await
    .map_err(|e| LlmError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        return Err(map_http_error(status, truncate(&text, 400)));
    }

    let mut stream = resp.bytes_stream();
    let mut buf = String::new();
    let mut inp = 0u64;
    let mut out = 0u64;
    let mut active_blocks: std::collections::BTreeMap<usize, ToolCallRequest> =
        std::collections::BTreeMap::new();
    let mut finish_reason = "stop".to_string();

    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Err(LlmError::Cancelled),
            next = stream.next() => {
                let Some(chunk) = next else { break };
                let bytes = chunk.map_err(|e| LlmError::Network(e.to_string()))?;
                buf.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(pos) = buf.find('\n') {
                    let line = buf[..pos].trim().to_string();
                    buf.drain(..=pos);
                    if !line.starts_with("data:") { continue; }
                    let data = line[5..].trim();
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                        match v.get("type").and_then(|t| t.as_str()).unwrap_or("") {
                            "message_start" => {
                                inp = v.pointer("/message/usage/input_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
                            }
                            "content_block_start" => {
                                let idx = v.get("index").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
                                if let Some(cb) = v.get("content_block") {
                                    if cb.get("type").and_then(|x| x.as_str()) == Some("tool_use") {
                                        let id = cb.get("id").and_then(|x| x.as_str()).unwrap_or("toolu_0").to_string();
                                        let name = cb.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                        active_blocks.insert(idx, ToolCallRequest { id, name, arguments_json: String::new() });
                                    }
                                }
                            }
                            "content_block_delta" => {
                                let idx = v.get("index").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
                                if let Some(d) = v.get("delta") {
                                    if let Some(t) = d.get("thinking").and_then(|x| x.as_str()) {
                                        let _ = tx.send(ToolStreamEvent::ThoughtDelta { delta: t.into() }).await;
                                    }
                                    if let Some(t) = d.get("text").and_then(|x| x.as_str()) {
                                        let _ = tx.send(ToolStreamEvent::TextDelta { delta: t.into() }).await;
                                    }
                                    if let Some(pj) = d.get("partial_json").and_then(|x| x.as_str()) {
                                        if let Some(tc) = active_blocks.get_mut(&idx) {
                                            tc.arguments_json.push_str(pj);
                                        }
                                    }
                                }
                            }
                            "content_block_stop" => {
                                let idx = v.get("index").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
                                if let Some(tc) = active_blocks.remove(&idx) {
                                    if !tc.name.is_empty() {
                                        let args = if tc.arguments_json.trim().is_empty() { "{}".into() } else { tc.arguments_json };
                                        let _ = tx.send(ToolStreamEvent::ToolCall {
                                            id: tc.id,
                                            name: tc.name,
                                            arguments_json: args,
                                        }).await;
                                    }
                                }
                            }
                            "message_delta" => {
                                out = v.pointer("/usage/output_tokens").and_then(|x| x.as_u64()).unwrap_or(out);
                                if let Some(sr) = v.pointer("/delta/stop_reason").and_then(|x| x.as_str()) {
                                    finish_reason = sr.to_string();
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    let cost = pricing::estimate_cost_usd(cfg.id.as_str(), &req.model, inp, out);
    let _ = tx
        .send(ToolStreamEvent::Usage {
            input_tokens: inp,
            output_tokens: out,
            estimated_cost_usd: cost,
        })
        .await;
    let _ = tx
        .send(ToolStreamEvent::Finish {
            reason: finish_reason,
        })
        .await;
    Ok(())
}

async fn stream_gemini_tools(
    client: &Client,
    cfg: &ProviderConfig,
    api_key: Option<Zeroizing<String>>,
    req: &ToolChatRequest,
    tx: &mpsc::Sender<ToolStreamEvent>,
    cancel: &CancellationToken,
) -> Result<(), LlmError> {
    let Some(key) = api_key.filter(|k| !k.trim().is_empty()) else {
        return Err(LlmError::MissingKey(cfg.display_name.clone()));
    };

    let system: String = req
        .messages
        .iter()
        .filter(|m| m.role == "system")
        .map(|m| m.content.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");

    let contents: Vec<serde_json::Value> = req
        .messages
        .iter()
        .filter(|m| m.role != "system")
        .map(|m| {
            if m.role == "tool" {
                let name = m.tool_name.clone().unwrap_or_else(|| "tool".into());
                json!({
                    "role": "user",
                    "parts": [{
                        "functionResponse": {
                            "name": name,
                            "response": { "content": m.content }
                        }
                    }]
                })
            } else if m.role == "assistant" && !m.tool_calls.is_empty() {
                let mut parts = Vec::new();
                if !m.content.is_empty() {
                    parts.push(json!({ "text": m.content }));
                }
                for c in &m.tool_calls {
                    let parsed_args: serde_json::Value =
                        serde_json::from_str(&c.arguments_json).unwrap_or_else(|_| json!({}));
                    parts.push(json!({
                        "functionCall": { "name": c.name, "args": parsed_args }
                    }));
                }
                json!({ "role": "model", "parts": parts })
            } else {
                let role = if m.role == "assistant" { "model" } else { "user" };
                json!({ "role": role, "parts": [{ "text": m.content }] })
            }
        })
        .collect();

    let mut body = json!({ "contents": contents });
    if !system.is_empty() {
        body["systemInstruction"] = json!({ "parts": [{ "text": system }] });
    }
    if !req.tools.is_empty() {
        let decls: Vec<serde_json::Value> = req
            .tools
            .iter()
            .map(|t| {
                json!({
                    "name": t.name,
                    "description": t.description,
                    "parameters": t.parameters
                })
            })
            .collect();
        body["tools"] = json!([{ "functionDeclarations": decls }]);
    }
    let mut gen_cfg = serde_json::Map::new();
    if let Some(max_tok) = req.max_tokens {
        gen_cfg.insert("maxOutputTokens".into(), json!(max_tok));
    }
    if let Some(budget) = req.effort.thinking_budget_tokens() {
        if req.model.contains("2.5") {
            gen_cfg.insert("thinkingConfig".into(), json!({ "thinkingBudget": budget }));
        }
    }
    if !gen_cfg.is_empty() {
        body["generationConfig"] = serde_json::Value::Object(gen_cfg);
    }

    let url = format!(
        "{}/models/{}:streamGenerateContent?alt=sse",
        cfg.base_url.trim_end_matches('/'),
        req.model
    );
    let resp = apply_custom_headers(
        client
            .post(&url)
            .header("x-goog-api-key", key.trim())
            .json(&body),
        &cfg.headers,
    )
    .send()
    .await
    .map_err(|e| LlmError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        return Err(map_http_error(status, truncate(&text, 400)));
    }

    let mut stream = resp.bytes_stream();
    let mut buf = String::new();
    let mut inp = 0u64;
    let mut out = 0u64;
    let mut saw_fc = false;

    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Err(LlmError::Cancelled),
            next = stream.next() => {
                let Some(chunk) = next else { break };
                let bytes = chunk.map_err(|e| LlmError::Network(e.to_string()))?;
                buf.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(pos) = buf.find('\n') {
                    let line = buf[..pos].trim().to_string();
                    buf.drain(..=pos);
                    if !line.starts_with("data:") { continue; }
                    let data = line[5..].trim();
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                        for tc in parse_gemini_function_calls(&v) {
                            saw_fc = true;
                            let _ = tx.send(ToolStreamEvent::ToolCall {
                                id: tc.id,
                                name: tc.name,
                                arguments_json: tc.arguments_json,
                            }).await;
                        }
                        if let Some(parts) = v.pointer("/candidates/0/content/parts").and_then(|p| p.as_array()) {
                            for p in parts {
                                let is_thought = p.get("thought").and_then(|t| t.as_bool()).unwrap_or(false);
                                if let Some(txt) = p.get("text").and_then(|t| t.as_str()) {
                                    if is_thought {
                                        let _ = tx.send(ToolStreamEvent::ThoughtDelta { delta: txt.into() }).await;
                                    } else {
                                        let _ = tx.send(ToolStreamEvent::TextDelta { delta: txt.into() }).await;
                                    }
                                }
                            }
                        }
                        if let Some(um) = v.get("usageMetadata") {
                            inp = um.get("promptTokenCount").and_then(|x| x.as_u64()).unwrap_or(inp);
                            out = um.get("candidatesTokenCount").and_then(|x| x.as_u64()).unwrap_or(out);
                        }
                    }
                }
            }
        }
    }

    let cost = pricing::estimate_cost_usd(cfg.id.as_str(), &req.model, inp, out);
    let _ = tx
        .send(ToolStreamEvent::Usage {
            input_tokens: inp,
            output_tokens: out,
            estimated_cost_usd: cost,
        })
        .await;
    let _ = tx
        .send(ToolStreamEvent::Finish {
            reason: if saw_fc { "tool_calls".into() } else { "stop".into() },
        })
        .await;
    Ok(())
}

async fn stream_ollama_tools(
    client: &Client,
    cfg: &ProviderConfig,
    req: &ToolChatRequest,
    tx: &mpsc::Sender<ToolStreamEvent>,
    cancel: &CancellationToken,
) -> Result<(), LlmError> {
    let url = format!("{}/api/chat", cfg.base_url.trim_end_matches('/'));
    let messages: Vec<serde_json::Value> = req
        .messages
        .iter()
        .map(|m| {
            if m.role == "tool" {
                json!({ "role": "tool", "content": m.content })
            } else {
                json!({ "role": m.role, "content": m.content })
            }
        })
        .collect();
    let mut body = json!({
        "model": req.model,
        "messages": messages,
        "stream": true
    });
    if !req.tools.is_empty() {
        let tools_json: Vec<serde_json::Value> = req
            .tools
            .iter()
            .map(|t| {
                json!({
                    "type": "function",
                    "function": {
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.parameters
                    }
                })
            })
            .collect();
        body["tools"] = json!(tools_json);
    }

    let resp = apply_custom_headers(client.post(&url).json(&body), &cfg.headers)
        .send()
        .await
        .map_err(|e| LlmError::Network(format!("Ollama unreachable at {url}: {e}")))?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        return Err(map_http_error(status, truncate(&text, 300)));
    }

    let mut stream = resp.bytes_stream();
    let mut buf = String::new();
    let mut inp = 0u64;
    let mut out = 0u64;
    let mut saw_tc = false;

    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Err(LlmError::Cancelled),
            next = stream.next() => {
                let Some(chunk) = next else { break };
                let bytes = chunk.map_err(|e| LlmError::Network(e.to_string()))?;
                buf.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(pos) = buf.find('\n') {
                    let line = buf[..pos].trim().to_string();
                    buf.drain(..=pos);
                    if line.is_empty() { continue; }
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                        for tc in parse_ollama_tool_calls(&v) {
                            saw_tc = true;
                            let _ = tx.send(ToolStreamEvent::ToolCall {
                                id: tc.id,
                                name: tc.name,
                                arguments_json: tc.arguments_json,
                            }).await;
                        }
                        if let Some(th) = v.pointer("/message/thinking").and_then(|x| x.as_str()) {
                            if !th.is_empty() {
                                let _ = tx.send(ToolStreamEvent::ThoughtDelta { delta: th.into() }).await;
                            }
                        }
                        if let Some(ct) = v.pointer("/message/content").and_then(|x| x.as_str()) {
                            if !ct.is_empty() {
                                let _ = tx.send(ToolStreamEvent::TextDelta { delta: ct.into() }).await;
                            }
                        }
                        if v.get("done").and_then(|x| x.as_bool()).unwrap_or(false) {
                            inp = v.get("prompt_eval_count").and_then(|x| x.as_u64()).unwrap_or(0);
                            out = v.get("eval_count").and_then(|x| x.as_u64()).unwrap_or(0);
                        }
                    }
                }
            }
        }
    }

    let _ = tx
        .send(ToolStreamEvent::Usage {
            input_tokens: inp,
            output_tokens: out,
            estimated_cost_usd: 0.0,
        })
        .await;
    let _ = tx
        .send(ToolStreamEvent::Finish {
            reason: if saw_tc { "tool_calls".into() } else { "stop".into() },
        })
        .await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_models_parses_openai_and_ollama_shapes() {
        let oai = json!({ "data": [{ "id": "gpt-4.1" }, { "id": "codex-mini-latest" }] });
        assert_eq!(extract_models_list(&ProviderId::Openai, &oai), vec!["gpt-4.1", "codex-mini-latest"]);

        let ol = json!({ "models": [{ "name": "llama3.2:latest" }] });
        assert_eq!(extract_models_list(&ProviderId::Ollama, &ol), vec!["llama3.2:latest"]);

        let gem = json!({ "models": [{ "name": "models/gemini-2.5-flash" }] });
        assert_eq!(extract_models_list(&ProviderId::Gemini, &gem), vec!["gemini-2.5-flash"]);
    }

    #[test]
    fn parses_openai_streaming_and_non_streaming_tool_calls() {
        let mut acc = std::collections::BTreeMap::new();
        accumulate_openai_tool_call_delta(
            &json!({
                "choices": [{
                    "delta": {
                        "tool_calls": [{
                            "index": 0,
                            "id": "call_abc",
                            "function": { "name": "check_scope", "arguments": "{\"target\":" }
                        }]
                    }
                }]
            }),
            &mut acc,
        );
        accumulate_openai_tool_call_delta(
            &json!({
                "choices": [{
                    "delta": {
                        "tool_calls": [{
                            "index": 0,
                            "function": { "arguments": "\"http://127.0.0.1:8080\"}" }
                        }]
                    }
                }]
            }),
            &mut acc,
        );
        assert_eq!(acc.len(), 1);
        assert_eq!(acc[&0].id, "call_abc");
        assert_eq!(acc[&0].name, "check_scope");
        assert_eq!(acc[&0].arguments_json, r#"{"target":"http://127.0.0.1:8080"}"#);

        let full = json!({
            "choices": [{
                "message": {
                    "tool_calls": [{
                        "id": "call_xyz",
                        "function": { "name": "list_files", "arguments": "{\"limit\":20}" }
                    }]
                }
            }]
        });
        let parsed = parse_openai_tool_calls(&full);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "list_files");
        assert_eq!(parsed[0].arguments_json, r#"{"limit":20}"#);
    }

    #[test]
    fn parses_anthropic_tool_use_blocks() {
        let v = json!({
            "content": [
                { "type": "text", "text": "Checking scope." },
                { "type": "tool_use", "id": "toolu_1", "name": "check_scope", "input": { "target": "http://127.0.0.1" } }
            ]
        });
        let calls = parse_anthropic_tool_use(&v);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].id, "toolu_1");
        assert_eq!(calls[0].name, "check_scope");
        assert!(calls[0].arguments_json.contains("127.0.0.1"));
    }

    #[test]
    fn parses_gemini_function_calls() {
        let v = json!({
            "candidates": [{
                "content": {
                    "parts": [
                        { "functionCall": { "name": "search_tools", "args": { "query": "jwt" } } }
                    ]
                }
            }]
        });
        let calls = parse_gemini_function_calls(&v);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].name, "search_tools");
        assert!(calls[0].arguments_json.contains("jwt"));
    }

    #[test]
    fn parses_ollama_tool_calls() {
        let v = json!({
            "message": {
                "tool_calls": [
                    { "function": { "name": "list_findings", "arguments": {} } }
                ]
            }
        });
        let calls = parse_ollama_tool_calls(&v);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].name, "list_findings");
        assert_eq!(calls[0].arguments_json, "{}");
    }
}
