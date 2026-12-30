use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RedactionReport {
    pub redacted_text: String,
    pub total_redactions: usize,
    pub categories: Vec<String>,
}

struct Rule {
    name: &'static str,
    regex: Regex,
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    vec![
        Rule {
            name: "PRIVATE_KEY",
            regex: Regex::new(
                r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?-----END [A-Z0-9 ]*PRIVATE KEY-----",
            )
            .unwrap(),
        },
        Rule {
            name: "ANTHROPIC_KEY",
            regex: Regex::new(r"\bsk-ant-[A-Za-z0-9\-_]{16,}\b").unwrap(),
        },
        Rule {
            name: "OPENAI_KEY",
            regex: Regex::new(r"\bsk-(?:proj-)?[A-Za-z0-9\-_]{20,}\b").unwrap(),
        },
        Rule {
            name: "GEMINI_KEY",
            regex: Regex::new(r"\bAIza[0-9A-Za-z\-_]{28,}\b").unwrap(),
        },
        Rule {
            name: "GITHUB_TOKEN",
            regex: Regex::new(r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}\b").unwrap(),
        },
        Rule {
            name: "AWS_ACCESS_KEY",
            regex: Regex::new(r"\bAKIA[0-9A-Z]{16}\b").unwrap(),
        },
        Rule {
            name: "JWT",
            regex: Regex::new(
                r"\beyJ[A-Za-z0-9\-_]{8,}\.eyJ[A-Za-z0-9\-_]{8,}\.[A-Za-z0-9\-_]{8,}\b",
            )
            .unwrap(),
        },
    ]
});

/// Scans text for known secret patterns and replaces matches with `[REDACTED:<TYPE>]`.
/// Always run before sending payloads to external cloud LLM APIs.
pub fn redact(input: &str) -> RedactionReport {
    let mut text = input.to_string();
    let mut total = 0usize;
    let mut categories = Vec::new();

    for rule in RULES.iter() {
        let count = rule.regex.find_iter(&text).count();
        if count > 0 {
            let replacement = format!("[REDACTED:{}]", rule.name);
            text = rule.regex.replace_all(&text, replacement.as_str()).into_owned();
            total += count;
            categories.push(rule.name.to_string());
        }
    }

    RedactionReport {
        redacted_text: text,
        total_redactions: total,
        categories,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_common_api_keys_and_jwt() {
        let raw = "openai=sk-proj-1234567890abcdefghijklmnop ant=sk-ant-1234567890abcdef aws=AKIAIOSFODNN7EXAMPLE";
        let report = redact(raw);
        assert!(report.total_redactions >= 3);
        assert!(report.redacted_text.contains("[REDACTED:OPENAI_KEY]"));
        assert!(report.redacted_text.contains("[REDACTED:ANTHROPIC_KEY]"));
        assert!(report.redacted_text.contains("[REDACTED:AWS_ACCESS_KEY]"));
        assert!(!report.redacted_text.contains("1234567890abcdef"));
    }

    #[test]
    fn leaves_normal_text_untouched() {
        let raw = "Hello world, explain Rust ownership.";
        let report = redact(raw);
        assert_eq!(report.total_redactions, 0);
        assert_eq!(report.redacted_text, raw);
    }
}
