use serde::{Deserialize, Serialize};

/// Rough per-1M token pricing table (USD). Users can override via pricing.json later.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelPrice {
    pub input_per_1m: f64,
    pub output_per_1m: f64,
}

pub fn lookup_price(provider_id: &str, model: &str) -> ModelPrice {
    let m = model.to_ascii_lowercase();
    if provider_id == "ollama" || m.ends_with(":free") || m == "openrouter/free" {
        return ModelPrice {
            input_per_1m: 0.0,
            output_per_1m: 0.0,
        };
    }
    if m.contains("opus") {
        ModelPrice { input_per_1m: 15.0, output_per_1m: 75.0 }
    } else if m.contains("haiku") {
        ModelPrice { input_per_1m: 0.8, output_per_1m: 4.0 }
    } else if m.contains("sonnet") || m.contains("claude") {
        ModelPrice { input_per_1m: 3.0, output_per_1m: 15.0 }
    } else if m.contains("deepseek-reasoner") || m.contains("deepseek-r1") {
        ModelPrice { input_per_1m: 0.55, output_per_1m: 2.19 }
    } else if m.contains("deepseek") {
        ModelPrice { input_per_1m: 0.27, output_per_1m: 1.10 }
    } else if m.contains("flash") {
        ModelPrice { input_per_1m: 0.15, output_per_1m: 0.60 }
    } else if m.contains("gemini") {
        ModelPrice { input_per_1m: 1.25, output_per_1m: 5.0 }
    } else if m.contains("mini") {
        ModelPrice { input_per_1m: 0.40, output_per_1m: 1.60 }
    } else if m.contains("codex") || m.contains("gpt") || m.contains("o3") || m.contains("o4") {
        ModelPrice { input_per_1m: 2.50, output_per_1m: 10.0 }
    } else {
        ModelPrice { input_per_1m: 1.0, output_per_1m: 3.0 }
    }
}

pub fn estimate_cost_usd(
    provider_id: &str,
    model: &str,
    input_tokens: u64,
    output_tokens: u64,
) -> f64 {
    let p = lookup_price(provider_id, model);
    (input_tokens as f64 / 1_000_000.0) * p.input_per_1m
        + (output_tokens as f64 / 1_000_000.0) * p.output_per_1m
}

/// Curated fallback catalog when a provider has not been probed yet.
pub fn suggested_models(provider_id: &str) -> Vec<&'static str> {
    match provider_id {
        "openai" => vec!["gpt-4.1", "gpt-4.1-mini", "codex-mini-latest", "o4-mini"],
        "anthropic" => vec!["claude-sonnet-4-20250514", "claude-3-7-sonnet-latest", "claude-3-5-haiku-latest"],
        "gemini" => vec!["gemini-2.5-pro", "gemini-2.5-flash", "gemini-2.0-flash"],
        "deepseek" => vec!["deepseek-chat", "deepseek-reasoner"],
        "openrouter" => vec!["openrouter/free", "anthropic/claude-sonnet-4", "openai/gpt-4.1", "deepseek/deepseek-r1"],
        "ollama" => vec!["llama3.2", "qwen2.5-coder", "deepseek-r1"],
        _ => vec!["local-model"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ollama_is_free_and_cloud_costs_positive() {
        assert_eq!(estimate_cost_usd("ollama", "llama3.2", 10_000, 5_000), 0.0);
        assert!(estimate_cost_usd("anthropic", "claude-sonnet-4", 100_000, 50_000) > 0.0);
        assert!(estimate_cost_usd("deepseek", "deepseek-reasoner", 100_000, 50_000) > 0.0);
        let haiku = lookup_price("anthropic", "claude-3-5-haiku-latest");
        assert!((haiku.input_per_1m - 0.8).abs() < f64::EPSILON);
        assert!((haiku.output_per_1m - 4.0).abs() < f64::EPSILON);
    }
}
