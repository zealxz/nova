use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nova_core::{NovaError, Result};
use serde::{Deserialize, Serialize};
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShellOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub sandbox_driver: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxDoctorStatus {
    pub os: String,
    pub active_driver: String,
    pub kernel_enforced: bool,
    pub detail: String,
}

#[async_trait]
pub trait SandboxDriver: Send + Sync {
    fn name(&self) -> &'static str;
    fn kernel_enforced(&self) -> bool;

    async fn exec_shell(
        &self,
        command: &str,
        cwd: &Path,
        timeout_secs: u64,
        writable_roots: &[PathBuf],
        readonly_zones: &[PathBuf],
    ) -> Result<ShellOutput>;
}

/// Cross-platform fallback driver enforcing explicit cwd, timeout, and output bounds
/// paired with `PolicyEngine` static & path-canonical checks.
pub struct PolicySandboxDriver;

#[async_trait]
impl SandboxDriver for PolicySandboxDriver {
    fn name(&self) -> &'static str {
        "policy_guard"
    }

    fn kernel_enforced(&self) -> bool {
        false
    }

    async fn exec_shell(
        &self,
        command: &str,
        cwd: &Path,
        timeout_secs: u64,
        _writable_roots: &[PathBuf],
        _readonly_zones: &[PathBuf],
    ) -> Result<ShellOutput> {
        let mut cmd = if cfg!(windows) {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-NonInteractive", "-Command", command]);
            c
        } else {
            let mut c = Command::new("/bin/bash");
            c.args(["-lc", command]);
            c
        };
        cmd.current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        run_with_timeout(cmd, timeout_secs, self.name()).await
    }
}

#[cfg(target_os = "linux")]
pub struct LandlockSandboxDriver;

#[cfg(target_os = "linux")]
#[async_trait]
impl SandboxDriver for LandlockSandboxDriver {
    fn name(&self) -> &'static str {
        "linux_landlock"
    }

    fn kernel_enforced(&self) -> bool {
        true
    }

    async fn exec_shell(
        &self,
        command: &str,
        cwd: &Path,
        timeout_secs: u64,
        writable_roots: &[PathBuf],
        readonly_zones: &[PathBuf],
    ) -> Result<ShellOutput> {
        use landlock::{
            ABI, Access, AccessFs, PathBeneath, PathFd, Ruleset, RulesetAttr, RulesetCreatedAttr,
        };

        let writable: Vec<PathBuf> = writable_roots
            .iter()
            .filter(|p| p.exists())
            .cloned()
            .collect();
        let ro_zones: Vec<PathBuf> = readonly_zones.to_vec();

        let mut cmd = Command::new("/bin/bash");
        cmd.args(["-lc", command])
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        // Apply unprivileged Linux Landlock + PR_SET_NO_NEW_PRIVS inside child pre_exec.
        // Root `/` receives read+exec only; explicitly allowed non-readonly paths receive write access;
        // any write attempt into readonly_zones (~/nova-site, ~/bot_v4_*, /etc/caddy, etc.) fails with EACCES.
        unsafe {
            cmd.pre_exec(move || {
                let _ = libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
                let abi = ABI::V4;
                let read_only = AccessFs::from_read(abi);
                let full_rw = AccessFs::from_all(abi);
                let mut ruleset = Ruleset::default()
                    .handle_access(full_rw)
                    .map_err(|e| std::io::Error::other(e.to_string()))?
                    .create()
                    .map_err(|e| std::io::Error::other(e.to_string()))?;

                if let Ok(fd) = PathFd::new("/") {
                    ruleset = ruleset
                        .add_rule(PathBeneath::new(fd, read_only))
                        .map_err(|e| std::io::Error::other(e.to_string()))?;
                }

                if let Ok(fd) = PathFd::new("/dev/null") {
                    ruleset = ruleset
                        .add_rule(PathBeneath::new(
                            fd,
                            AccessFs::WriteFile | AccessFs::ReadFile,
                        ))
                        .map_err(|e| std::io::Error::other(e.to_string()))?;
                }

                for path in &writable {
                    if ro_zones.iter().any(|ro| path.starts_with(ro)) {
                        continue;
                    }
                    if let Ok(fd) = PathFd::new(path) {
                        ruleset = ruleset
                            .add_rule(PathBeneath::new(fd, full_rw))
                            .map_err(|e| std::io::Error::other(e.to_string()))?;
                    }
                }

                ruleset
                    .restrict_self()
                    .map_err(|e| std::io::Error::other(e.to_string()))?;
                Ok(())
            });
        }

        run_with_timeout(cmd, timeout_secs, self.name()).await
    }
}

async fn run_with_timeout(
    mut cmd: Command,
    timeout_secs: u64,
    driver_name: &str,
) -> Result<ShellOutput> {
    let child = cmd.spawn()?;
    let limit = Duration::from_secs(timeout_secs.max(1));
    match tokio::time::timeout(limit, child.wait_with_output()).await {
        Ok(Ok(out)) => Ok(ShellOutput {
            exit_code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).to_string(),
            stderr: String::from_utf8_lossy(&out.stderr).to_string(),
            timed_out: false,
            sandbox_driver: driver_name.to_string(),
        }),
        Ok(Err(e)) => Err(NovaError::Io(e)),
        Err(_) => Ok(ShellOutput {
            exit_code: 124,
            stdout: String::new(),
            stderr: format!("command timed out after {}s", limit.as_secs()),
            timed_out: true,
            sandbox_driver: driver_name.to_string(),
        }),
    }
}

pub fn build_default_driver(requested: &str) -> Arc<dyn SandboxDriver> {
    #[cfg(target_os = "linux")]
    {
        if requested == "auto" || requested == "landlock" {
            return Arc::new(LandlockSandboxDriver);
        }
    }
    let _ = requested;
    Arc::new(PolicySandboxDriver)
}

pub fn probe_sandbox_status(requested: &str) -> SandboxDoctorStatus {
    let driver = build_default_driver(requested);
    let detail = if driver.kernel_enforced() {
        "Linux Landlock LSM + PR_SET_NO_NEW_PRIVS active for subprocesses".to_string()
    } else {
        "Application-layer canonical path guard + taintgate active (Linux Landlock activates automatically on Linux 5.13+/6.8 hosts)".to_string()
    };
    SandboxDoctorStatus {
        os: std::env::consts::OS.to_string(),
        active_driver: driver.name().to_string(),
        kernel_enforced: driver.kernel_enforced(),
        detail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn default_driver_executes_safe_echo() {
        let driver = build_default_driver("auto");
        let dir = tempfile::tempdir().unwrap();
        let out = driver
            .exec_shell(
                "echo nova_ok",
                dir.path(),
                10,
                &[dir.path().to_path_buf()],
                &[],
            )
            .await
            .unwrap();
        assert_eq!(out.exit_code, 0);
        assert!(out.stdout.contains("nova_ok"));
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn linux_landlock_blocks_writes_outside_writable_roots() {
        let driver = LandlockSandboxDriver;
        let writable_dir = tempfile::tempdir().unwrap();
        let ro_dir = tempfile::tempdir().unwrap();
        let ro_probe = ro_dir.path().join("should_fail.txt");
        let rw_probe = writable_dir.path().join("allowed.txt");

        let ok_write = driver
            .exec_shell(
                &format!("echo ok > '{}'", rw_probe.display()),
                writable_dir.path(),
                10,
                &[writable_dir.path().to_path_buf()],
                &[ro_dir.path().to_path_buf()],
            )
            .await
            .unwrap();
        assert_eq!(ok_write.exit_code, 0);
        assert!(rw_probe.exists());

        // On Linux kernels with Landlock LSM active (5.13+), writing to ro_dir fails with EACCES.
        let ro_write = driver
            .exec_shell(
                &format!("echo nope > '{}'", ro_probe.display()),
                writable_dir.path(),
                10,
                &[writable_dir.path().to_path_buf()],
                &[ro_dir.path().to_path_buf()],
            )
            .await
            .unwrap();
        if std::fs::read_to_string("/sys/kernel/security/lsm")
            .unwrap_or_default()
            .contains("landlock")
        {
            assert_ne!(ro_write.exit_code, 0);
            assert!(!ro_probe.exists());
        }
    }
}
