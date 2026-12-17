use std::path::{Component, Path, PathBuf};

use nova_core::ActionTier;
use nova_core::config::{SandboxConfig, expand_tilde};
use serde::{Deserialize, Serialize};

/// Turn-level provenance taint tracker (`taintgate` pattern).
/// Once untrusted external content (web fetch, external email, third-party files) enters a turn,
/// `tainted` flips to true and escalates write/external tool calls to explicit approval (`ASK`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TaintContext {
    tainted: bool,
    sources: Vec<String>,
}

impl TaintContext {
    pub fn mark_tainted(&mut self, source: impl Into<String>) {
        self.tainted = true;
        let s = source.into();
        if !self.sources.contains(&s) {
            self.sources.push(s);
        }
    }

    pub fn is_tainted(&self) -> bool {
        self.tainted
    }

    pub fn sources(&self) -> &[String] {
        &self.sources
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum PolicyDecision {
    Allow,
    Deny { reason: String },
    AskApproval { reason: String, tainted: bool },
}

#[derive(Debug, Clone)]
pub struct PolicyEngine {
    readonly_zones: Vec<PathBuf>,
    denied_paths: Vec<PathBuf>,
    taint_escalation_enabled: bool,
    require_approval_for_external: bool,
}

impl PolicyEngine {
    pub fn from_config(cfg: &SandboxConfig) -> Self {
        let readonly_zones = cfg
            .readonly_zones
            .iter()
            .map(|p| normalize_path(&expand_tilde(p)))
            .collect();
        let denied_paths = cfg
            .denied_paths
            .iter()
            .map(|p| normalize_path(&expand_tilde(p)))
            .collect();
        Self {
            readonly_zones,
            denied_paths,
            taint_escalation_enabled: cfg.taint_escalation_enabled,
            require_approval_for_external: cfg.require_approval_for_external,
        }
    }

    /// Appends non-bypassable Nova vault secret & database files (`.env`, SQLite DB + WAL/SHM)
    /// into `denied_paths` so agent file/shell tools can never read or overwrite private credentials
    /// or raw vault files directly even if user config clears `sandbox.denied_paths`.
    pub fn with_protected_home(mut self, nova_home_root: &Path, db_filename: &str) -> Self {
        let protected = [
            nova_home_root.join(".env"),
            nova_home_root.join(db_filename),
            nova_home_root.join(format!("{db_filename}-wal")),
            nova_home_root.join(format!("{db_filename}-shm")),
            nova_home_root.join(format!("{db_filename}-journal")),
        ];
        for path in protected {
            let norm = normalize_path(&path);
            if !self.denied_paths.iter().any(|existing| {
                path_starts_with_ci(&norm, existing) && path_starts_with_ci(existing, &norm)
            }) {
                self.denied_paths.push(norm);
            }
        }
        self
    }

    pub fn readonly_zones(&self) -> &[PathBuf] {
        &self.readonly_zones
    }

    pub fn denied_paths(&self) -> &[PathBuf] {
        &self.denied_paths
    }

    pub fn evaluate_path_access(
        &self,
        target: &Path,
        is_write: bool,
        taint: &TaintContext,
    ) -> PolicyDecision {
        let normalized = normalize_path(target);

        for denied in &self.denied_paths {
            if path_starts_with_ci(&normalized, denied) {
                return PolicyDecision::Deny {
                    reason: format!(
                        "path '{}' falls inside denied security boundary '{}'",
                        normalized.display(),
                        denied.display()
                    ),
                };
            }
        }

        if is_write {
            for zone in &self.readonly_zones {
                if path_starts_with_ci(&normalized, zone) {
                    return PolicyDecision::Deny {
                        reason: format!(
                            "write denied: '{}' is inside strict readonly zone '{}'",
                            normalized.display(),
                            zone.display()
                        ),
                    };
                }
            }
            if self.taint_escalation_enabled && taint.is_tainted() {
                return PolicyDecision::AskApproval {
                    reason: format!(
                        "turn is tainted by external input ({}); explicit approval required before writing '{}'",
                        taint.sources().join(", "),
                        normalized.display()
                    ),
                    tainted: true,
                };
            }
        }

        PolicyDecision::Allow
    }

    pub fn evaluate_tool_action(
        &self,
        tool_name: &str,
        tier: ActionTier,
        taint: &TaintContext,
        command_text: Option<&str>,
    ) -> PolicyDecision {
        if let Some(cmd) = command_text
            && let Some(reason) = self.check_forbidden_shell_patterns(cmd)
        {
            return PolicyDecision::Deny { reason };
        }

        match tier {
            ActionTier::ReadOnly => PolicyDecision::Allow,
            ActionTier::LocalWrite => {
                if self.taint_escalation_enabled && taint.is_tainted() {
                    PolicyDecision::AskApproval {
                        reason: format!(
                            "taintgate escalation: tool '{tool_name}' attempts local mutation after ingesting untrusted data ({})",
                            taint.sources().join(", ")
                        ),
                        tainted: true,
                    }
                } else {
                    PolicyDecision::Allow
                }
            }
            ActionTier::ExternalSideEffect => {
                if self.require_approval_for_external || taint.is_tainted() {
                    PolicyDecision::AskApproval {
                        reason: format!(
                            "external side-effect gate: explicit confirmation required for '{tool_name}'"
                        ),
                        tainted: taint.is_tainted(),
                    }
                } else {
                    PolicyDecision::Allow
                }
            }
        }
    }

    fn check_forbidden_shell_patterns(&self, cmd: &str) -> Option<String> {
        let lower = cmd.to_lowercase();
        const CATASTROPHIC: &[&str] = &[
            "rm -rf /",
            "rm -rf /*",
            "mkfs.",
            "dd if=",
            ":(){:|:&};:",
            "chmod -r 777 /",
        ];
        for pat in CATASTROPHIC {
            if lower.contains(pat) {
                return Some(format!("catastrophic shell pattern blocked: '{pat}'"));
            }
        }

        let looks_mutating = [
            "rm ",
            "mv ",
            "cp ",
            "sed -i",
            "tee ",
            "> ",
            ">>",
            "truncate",
            "chmod",
            "chown",
            "systemctl stop",
            "systemctl disable",
            "systemctl restart",
            "git reset",
            "git clean",
        ]
        .iter()
        .any(|op| lower.contains(op));

        if looks_mutating {
            for zone in &self.readonly_zones {
                let z = zone.to_string_lossy().to_lowercase();
                if !z.is_empty() && lower.contains(&z) {
                    return Some(format!(
                        "shell mutation targeting readonly zone '{}' blocked by policy",
                        zone.display()
                    ));
                }
                if let Some(base) = zone.file_name().and_then(|s| s.to_str()) {
                    let b = base.to_lowercase();
                    if b.len() >= 5 && lower.contains(&b) {
                        return Some(format!(
                            "shell mutation referencing protected zone '{base}' blocked by policy"
                        ));
                    }
                }
            }
        }

        for denied in &self.denied_paths {
            let d = denied.to_string_lossy().to_lowercase();
            if !d.is_empty() && lower.contains(&d) {
                return Some(format!(
                    "shell access to denied path '{}' blocked",
                    denied.display()
                ));
            }
            if let Some(fname) = denied.file_name().and_then(|s| s.to_str()) {
                let f = fname.to_lowercase();
                if matches!(f.as_str(), ".env" | "nova_memory.sqlite")
                    && (lower.contains(&format!("/{f}"))
                        || lower.contains(&format!("\\{f}"))
                        || lower.split_whitespace().any(|tok| {
                            let clean = tok.trim_matches(|c| matches!(c, '"' | '\'' | ';' | '`'));
                            clean == f
                                || clean.ends_with(&format!("/{f}"))
                                || clean.ends_with(&format!("\\{f}"))
                        }))
                {
                    return Some(format!(
                        "shell access referencing protected vault file '{fname}' blocked"
                    ));
                }
            }
        }

        None
    }
}

pub fn normalize_path(path: &Path) -> PathBuf {
    if let Ok(canon) = std::fs::canonicalize(path) {
        return strip_windows_verbatim(canon);
    }
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let mut lexical = PathBuf::new();
    for comp in abs.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                lexical.pop();
            }
            other => lexical.push(other.as_os_str()),
        }
    }

    // Walk up to the nearest existing ancestor and canonicalize it so symlinked parents
    // (such as macOS /var -> /private/var or symlinked workspaces on Linux) still match
    // canonical readonly_zones and denied_paths for not-yet-created target files.
    let mut probe = lexical.as_path();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    while let Some(parent) = probe.parent() {
        if let Some(name) = probe.file_name() {
            tail.push(name.to_os_string());
        }
        if let Ok(mut resolved) = std::fs::canonicalize(parent) {
            for seg in tail.into_iter().rev() {
                resolved.push(seg);
            }
            return strip_windows_verbatim(resolved);
        }
        probe = parent;
    }

    strip_windows_verbatim(lexical)
}

fn strip_windows_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        p
    }
}

fn path_starts_with_ci(path: &Path, prefix: &Path) -> bool {
    if cfg!(windows) {
        let p = path.to_string_lossy().replace('/', "\\").to_lowercase();
        let pre = prefix.to_string_lossy().replace('/', "\\").to_lowercase();
        p == pre || p.starts_with(&format!("{pre}\\"))
    } else {
        path.starts_with(prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_writes_into_readonly_zones_and_allows_reads() {
        let dir = tempfile::tempdir().unwrap();
        let site = dir.path().join("nova-site");
        let bot = dir.path().join("bot_v4_ops");
        let work = dir.path().join("workspace");
        std::fs::create_dir_all(&site).unwrap();
        std::fs::create_dir_all(&bot).unwrap();
        std::fs::create_dir_all(&work).unwrap();

        let cfg = SandboxConfig {
            driver: "auto".to_string(),
            readonly_zones: vec![
                site.to_string_lossy().to_string(),
                bot.to_string_lossy().to_string(),
            ],
            denied_paths: vec![dir.path().join("ssh_keys").to_string_lossy().to_string()],
            taint_escalation_enabled: true,
            require_approval_for_external: true,
        };
        let engine = PolicyEngine::from_config(&cfg);
        let clean_taint = TaintContext::default();

        assert_eq!(
            engine.evaluate_path_access(&site.join("index.html"), false, &clean_taint),
            PolicyDecision::Allow
        );
        assert!(matches!(
            engine.evaluate_path_access(&site.join("index.html"), true, &clean_taint),
            PolicyDecision::Deny { .. }
        ));
        assert!(matches!(
            engine.evaluate_path_access(&work.join("../bot_v4_ops/state.json"), true, &clean_taint),
            PolicyDecision::Deny { .. }
        ));
        assert_eq!(
            engine.evaluate_path_access(&work.join("draft.md"), true, &clean_taint),
            PolicyDecision::Allow
        );
    }

    #[test]
    fn taintgate_escalates_writes_after_untrusted_web_fetch() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("work");
        std::fs::create_dir_all(&work).unwrap();
        let engine = PolicyEngine::from_config(&SandboxConfig::default());

        let mut taint = TaintContext::default();
        assert_eq!(
            engine.evaluate_tool_action("write_file", ActionTier::LocalWrite, &taint, None),
            PolicyDecision::Allow
        );

        taint.mark_tainted("web_fetch:https://untrusted.example");
        assert!(matches!(
            engine.evaluate_tool_action("write_file", ActionTier::LocalWrite, &taint, None),
            PolicyDecision::AskApproval { tainted: true, .. }
        ));
        assert!(matches!(
            engine.evaluate_tool_action(
                "qq_mail_send",
                ActionTier::ExternalSideEffect,
                &TaintContext::default(),
                None
            ),
            PolicyDecision::AskApproval { .. }
        ));
    }

    #[test]
    fn protected_home_blocks_env_and_sqlite_reads_even_with_empty_config() {
        let dir = tempfile::tempdir().unwrap();
        let nova_home = dir.path().join("nova_home");
        let workspace = nova_home.join("workspace");
        std::fs::create_dir_all(&workspace).unwrap();
        std::fs::write(nova_home.join(".env"), "NOVA_OPENAI_API_KEY=secret").unwrap();
        std::fs::write(nova_home.join("nova_memory.sqlite"), "sqlite").unwrap();

        let empty_cfg = SandboxConfig {
            driver: "auto".to_string(),
            readonly_zones: Vec::new(),
            denied_paths: Vec::new(),
            taint_escalation_enabled: true,
            require_approval_for_external: true,
        };
        let engine = PolicyEngine::from_config(&empty_cfg)
            .with_protected_home(&nova_home, "nova_memory.sqlite");
        let clean = TaintContext::default();

        assert!(matches!(
            engine.evaluate_path_access(&nova_home.join(".env"), false, &clean),
            PolicyDecision::Deny { .. }
        ));
        assert!(matches!(
            engine.evaluate_path_access(&workspace.join("../.env"), false, &clean),
            PolicyDecision::Deny { .. }
        ));
        assert!(matches!(
            engine.evaluate_path_access(&nova_home.join("nova_memory.sqlite"), false, &clean),
            PolicyDecision::Deny { .. }
        ));
        assert!(matches!(
            engine.evaluate_tool_action(
                "shell_exec",
                ActionTier::LocalWrite,
                &clean,
                Some("cat ../.env")
            ),
            PolicyDecision::Deny { .. }
        ));
        assert_eq!(
            engine.evaluate_path_access(&workspace.join("notes.md"), true, &clean),
            PolicyDecision::Allow
        );
    }
}
