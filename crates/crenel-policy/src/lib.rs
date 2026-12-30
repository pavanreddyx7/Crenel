use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RuleEffect {
    Deny,
    Ask,
    Allow,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRule {
    pub id: String,
    pub effect: RuleEffect,
    /// Pattern like `command(rm -rf)`, `command(curl)`, `read_file(/etc)`, `url(localhost)`
    pub pattern: String,
}

impl PermissionRule {
    pub fn new(effect: RuleEffect, pattern: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            effect,
            pattern: pattern.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PolicyDecision {
    Allow,
    Ask,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyCheckResult {
    pub decision: PolicyDecision,
    pub matched_rule: Option<String>,
    pub reason: String,
}

/// Default rules protecting sensitive host assets outside the LLM.
pub fn default_rules() -> Vec<PermissionRule> {
    vec![
        PermissionRule::new(RuleEffect::Deny, "command(rm -rf /)"),
        PermissionRule::new(RuleEffect::Deny, "command(mkfs)"),
        PermissionRule::new(RuleEffect::Deny, "command(dd if=)"),
        PermissionRule::new(RuleEffect::Deny, "command(:(){)"),
        PermissionRule::new(RuleEffect::Deny, "read_file(.ssh)"),
        PermissionRule::new(RuleEffect::Deny, "read_file(.gnupg)"),
        PermissionRule::new(RuleEffect::Deny, "read_file(.env)"),
        PermissionRule::new(RuleEffect::Ask, "command(sudo)"),
        PermissionRule::new(RuleEffect::Ask, "command(rm -rf)"),
        PermissionRule::new(RuleEffect::Ask, "command(git push --force)"),
        PermissionRule::new(RuleEffect::Allow, "command(git status)"),
        PermissionRule::new(RuleEffect::Allow, "command(git diff)"),
        PermissionRule::new(RuleEffect::Allow, "command(ls)"),
        PermissionRule::new(RuleEffect::Allow, "command(pwd)"),
    ]
}

/// Evaluates rules with strict precedence: `Deny > Ask > Allow`.
pub fn evaluate(rules: &[PermissionRule], action: &str, target: &str) -> PolicyCheckResult {
    let target_l = target.to_ascii_lowercase();
    let prefix = format!("{}({})", action.to_ascii_lowercase(), "");
    let action_key = prefix.trim_end_matches(')');

    let mut matched_ask: Option<String> = None;
    let mut matched_allow: Option<String> = None;

    for rule in rules {
        let p = rule.pattern.trim();
        let Some((rule_action, rest)) = p.split_once('(') else {
            continue;
        };
        let rule_val = rest.trim_end_matches(')').trim().to_ascii_lowercase();
        if rule_action.trim().to_ascii_lowercase() != action_key.trim_end_matches('(') {
            continue;
        }
        if !rule_val.is_empty() && target_l.contains(&rule_val) {
            match rule.effect {
                RuleEffect::Deny => {
                    return PolicyCheckResult {
                        decision: PolicyDecision::Deny,
                        matched_rule: Some(rule.pattern.clone()),
                        reason: format!("Blocked by deny rule `{}`", rule.pattern),
                    };
                }
                RuleEffect::Ask => {
                    if matched_ask.is_none() {
                        matched_ask = Some(rule.pattern.clone());
                    }
                }
                RuleEffect::Allow => {
                    if matched_allow.is_none() {
                        matched_allow = Some(rule.pattern.clone());
                    }
                }
            }
        }
    }

    if let Some(rule) = matched_ask {
        return PolicyCheckResult {
            decision: PolicyDecision::Ask,
            matched_rule: Some(rule.clone()),
            reason: format!("Approval required by rule `{rule}`"),
        };
    }
    if let Some(rule) = matched_allow {
        return PolicyCheckResult {
            decision: PolicyDecision::Allow,
            matched_rule: Some(rule.clone()),
            reason: format!("Allowed by rule `{rule}`"),
        };
    }

    PolicyCheckResult {
        decision: PolicyDecision::Allow,
        matched_rule: None,
        reason: "No blocking rule matched (sandboxed execution recommended)".into(),
    }
}

pub fn bwrap_available() -> bool {
    std::process::Command::new("which")
        .arg("bwrap")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Builds a hardened Linux `bubblewrap` command line wrapping `sh -c <cmd>`.
/// Mounts OS system paths read-only, mounts `workspace_dir` read-write,
/// isolates PID/IPC, and blocks host `~/.ssh`, `~/.gnupg`, and `~/.config/crenel`.
pub fn build_bwrap_args(workspace_dir: &Path, command: &str, allow_network: bool) -> Vec<String> {
    let ws = workspace_dir.display().to_string();
    let mut args = vec![
        "--ro-bind".into(), "/usr".into(), "/usr".into(),
        "--ro-bind".into(), "/lib".into(), "/lib".into(),
        "--ro-bind".into(), "/bin".into(), "/bin".into(),
        "--ro-bind".into(), "/etc".into(), "/etc".into(),
        "--dev".into(), "/dev".into(),
        "--proc".into(), "/proc".into(),
        "--tmpfs".into(), "/tmp".into(),
        "--tmpfs".into(), "/root".into(),
        "--bind".into(), ws.clone(), ws.clone(),
        "--chdir".into(), ws,
        "--unshare-pid".into(),
        "--unshare-ipc".into(),
        "--die-with-parent".into(),
    ];
    if Path::new("/lib64").exists() {
        args.extend(["--ro-bind".into(), "/lib64".into(), "/lib64".into()]);
    }
    if !allow_network {
        args.push("--unshare-net".into());
    }
    args.extend(["--".into(), "sh".into(), "-c".into(), command.to_string()]);
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precedence_is_strictly_deny_over_ask_over_allow() {
        let mut rules = default_rules();
        rules.push(PermissionRule::new(RuleEffect::Allow, "command(rm -rf)"));
        rules.push(PermissionRule::new(RuleEffect::Ask, "command(rm -rf /tmp)"));
        rules.push(PermissionRule::new(RuleEffect::Deny, "command(rm -rf /)"));

        assert_eq!(evaluate(&rules, "command", "rm -rf /").decision, PolicyDecision::Deny);
        assert_eq!(evaluate(&rules, "command", "sudo ls").decision, PolicyDecision::Ask);
        assert_eq!(evaluate(&rules, "command", "git status").decision, PolicyDecision::Allow);
        assert_eq!(evaluate(&rules, "read_file", "/home/user/.ssh/id_rsa").decision, PolicyDecision::Deny);
    }

    #[test]
    fn bwrap_args_isolate_network_when_disabled() {
        let args = build_bwrap_args(Path::new("/tmp/ws"), "ls", false);
        assert!(args.contains(&"--unshare-net".to_string()));
        assert!(args.contains(&"--unshare-pid".to_string()));
    }
}
