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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ContainerRuntime {
    #[default]
    Auto,
    Bubblewrap,
    Podman,
    Docker,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum EgressPolicy {
    #[default]
    ScopeOnly,
    None,
}

/// Hardened container resource & isolation defaults shared with `crenel-fabric-go`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ContainerLimits {
    pub runtime: ContainerRuntime,
    pub memory_mb: u32,
    pub cpus: f32,
    pub pids_limit: u32,
    pub timeout_sec: u32,
    pub egress_policy: EgressPolicy,
    pub read_only_root: bool,
    pub drop_all_caps: bool,
    pub no_new_privileges: bool,
    pub tmpfs_size_mb: u32,
}

impl Default for ContainerLimits {
    fn default() -> Self {
        Self {
            runtime: ContainerRuntime::Auto,
            memory_mb: 512,
            cpus: 1.0,
            pids_limit: 128,
            timeout_sec: 120,
            egress_policy: EgressPolicy::ScopeOnly,
            read_only_root: true,
            drop_all_caps: true,
            no_new_privileges: true,
            tmpfs_size_mb: 64,
        }
    }
}

impl ContainerLimits {
    pub const MIN_MEMORY_MB: u32 = 64;
    pub const MAX_MEMORY_MB: u32 = 8192;
    pub const MIN_TIMEOUT_SEC: u32 = 1;
    pub const MAX_TIMEOUT_SEC: u32 = 3600;
    pub const MIN_PIDS_LIMIT: u32 = 16;
    pub const MAX_PIDS_LIMIT: u32 = 1024;
    pub const MIN_TMPFS_MB: u32 = 16;
    pub const MAX_TMPFS_MB: u32 = 512;
    pub const MAX_OUTPUT_BYTES: usize = 4 * 1024 * 1024;

    /// Returns a clamped copy enforcing safe upper and lower bounds.
    pub fn sanitized(&self) -> Self {
        let cpus = if self.cpus.is_finite() {
            self.cpus.clamp(0.25, 8.0)
        } else {
            1.0
        };
        Self {
            runtime: self.runtime,
            memory_mb: self.memory_mb.clamp(Self::MIN_MEMORY_MB, Self::MAX_MEMORY_MB),
            cpus,
            pids_limit: self.pids_limit.clamp(Self::MIN_PIDS_LIMIT, Self::MAX_PIDS_LIMIT),
            timeout_sec: self.timeout_sec.clamp(Self::MIN_TIMEOUT_SEC, Self::MAX_TIMEOUT_SEC),
            egress_policy: self.egress_policy,
            read_only_root: true,
            drop_all_caps: true,
            no_new_privileges: true,
            tmpfs_size_mb: self.tmpfs_size_mb.clamp(Self::MIN_TMPFS_MB, Self::MAX_TMPFS_MB),
        }
    }

    /// Returns default hardened limits tuned for the given tool risk tier.
    pub fn for_risk_tier(risk_tier: &str) -> Self {
        match risk_tier.trim().to_ascii_lowercase().as_str() {
            "exploit_verify" => Self {
                memory_mb: 512,
                pids_limit: 96,
                timeout_sec: 90,
                ..Self::default()
            },
            "intrusive" => Self {
                memory_mb: 512,
                pids_limit: 128,
                timeout_sec: 120,
                ..Self::default()
            },
            "active_safe" => Self {
                memory_mb: 512,
                pids_limit: 128,
                timeout_sec: 180,
                ..Self::default()
            },
            _ => Self {
                memory_mb: 384,
                pids_limit: 96,
                timeout_sec: 120,
                ..Self::default()
            },
        }
    }

    /// Builds hardened rootless Podman/Docker CLI flags matching Stage 4 §4.
    pub fn build_container_args(
        &self,
        image: &str,
        binary: &str,
        tool_args: &[String],
        proxy_url: Option<&str>,
    ) -> Vec<String> {
        let lim = self.sanitized();
        let mut args = vec![
            "run".into(),
            "--rm".into(),
            "--read-only".into(),
            "--cap-drop=ALL".into(),
            "--security-opt=no-new-privileges".into(),
            "--pids-limit".into(),
            lim.pids_limit.to_string(),
            "--memory".into(),
            format!("{}m", lim.memory_mb),
            "--cpus".into(),
            format!("{:.2}", lim.cpus),
            "--tmpfs".into(),
            format!("/tmp:rw,noexec,nosuid,size={}m", lim.tmpfs_size_mb),
            "--user".into(),
            "65532:65532".into(),
        ];

        match lim.egress_policy {
            EgressPolicy::None => args.push("--network=none".into()),
            EgressPolicy::ScopeOnly => {
                if let Some(proxy) = proxy_url.filter(|s| !s.trim().is_empty()) {
                    args.extend([
                        "-e".into(), format!("HTTP_PROXY={proxy}"),
                        "-e".into(), format!("HTTPS_PROXY={proxy}"),
                        "-e".into(), format!("http_proxy={proxy}"),
                        "-e".into(), format!("https_proxy={proxy}"),
                        "-e".into(), "NO_PROXY=".into(),
                        "-e".into(), "no_proxy=".into(),
                    ]);
                }
            }
        }

        args.push(image.to_string());
        args.push(binary.to_string());
        args.extend(tool_args.iter().cloned());
        args
    }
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

    #[test]
    fn container_limits_defaults_and_sanitization() {
        let def = ContainerLimits::default();
        assert_eq!(def.runtime, ContainerRuntime::Auto);
        assert_eq!(def.egress_policy, EgressPolicy::ScopeOnly);
        assert_eq!(def.memory_mb, 512);
        assert_eq!(def.timeout_sec, 120);
        assert!(def.read_only_root && def.drop_all_caps && def.no_new_privileges);

        let extreme = ContainerLimits {
            memory_mb: 1,
            cpus: 99.0,
            pids_limit: 99999,
            timeout_sec: 0,
            tmpfs_size_mb: 1,
            read_only_root: false,
            drop_all_caps: false,
            no_new_privileges: false,
            ..def
        }
        .sanitized();

        assert_eq!(extreme.memory_mb, ContainerLimits::MIN_MEMORY_MB);
        assert_eq!(extreme.cpus, 8.0);
        assert_eq!(extreme.pids_limit, ContainerLimits::MAX_PIDS_LIMIT);
        assert_eq!(extreme.timeout_sec, ContainerLimits::MIN_TIMEOUT_SEC);
        assert_eq!(extreme.tmpfs_size_mb, ContainerLimits::MIN_TMPFS_MB);
        assert!(extreme.read_only_root && extreme.drop_all_caps && extreme.no_new_privileges);
    }

    #[test]
    fn container_limits_serde_and_flags() {
        let json = r#"{"runtime":"podman","memory_mb":256,"timeout_sec":60,"egress_policy":"none"}"#;
        let parsed: ContainerLimits = serde_json::from_str(json).expect("deserialize");
        assert_eq!(parsed.runtime, ContainerRuntime::Podman);
        assert_eq!(parsed.memory_mb, 256);
        assert_eq!(parsed.timeout_sec, 60);
        assert_eq!(parsed.egress_policy, EgressPolicy::None);

        let flags = parsed.build_container_args(
            "crenel/web-recon:v4.0",
            "nmap",
            &["-sV".into()],
            None,
        );
        assert!(flags.contains(&"--rm".to_string()));
        assert!(flags.contains(&"--read-only".to_string()));
        assert!(flags.contains(&"--cap-drop=ALL".to_string()));
        assert!(flags.contains(&"--security-opt=no-new-privileges".to_string()));
        assert!(flags.contains(&"--network=none".to_string()));
        assert!(flags.contains(&"256m".to_string()));
    }

    #[test]
    fn container_limits_risk_tier_tuning() {
        let exploit = ContainerLimits::for_risk_tier("exploit_verify");
        assert_eq!(exploit.timeout_sec, 90);
        assert_eq!(exploit.pids_limit, 96);
    }
}
