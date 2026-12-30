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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedChatRequest {
    pub provider_id: ProviderId,
    pub model: String,
    pub effort: EffortLevel,
    pub messages: Vec<ChatMessage>,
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
            let url = format!("{base}/models?key={}", key.trim());
            apply_custom_headers(client.get(&url), &cfg.headers)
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
                    if data == "[DONE]" { break; }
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

    if !saw_usage {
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
        if req.model.contains("sonnet-4") || req.model.contains("3-7") || req.model.contains("opus-4") {
            let safe_budget = budget.min(max_tokens.saturating_sub(512).max(1024));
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
    if let Some(budget) = req.effort.thinking_budget_tokens() {
        if req.model.contains("2.5") {
            body["generationConfig"] = json!({ "thinkingConfig": { "thinkingBudget": budget } });
        }
    }

    let url = format!(
        "{}/models/{}:streamGenerateContent?alt=sse&key={}",
        cfg.base_url.trim_end_matches('/'),
        req.model,
        key.trim()
    );
    let resp = apply_custom_headers(client.post(&url).json(&body), &cfg.headers)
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
}
