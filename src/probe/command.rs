//! Running other programs for the values they print.

use std::process::Command;

use tracing::debug_span;

use super::ProbeError;

/// Run a command and return stdout trimmed, or Err if it fails or produces empty output.
pub(super) fn run_command(cmd: &str, args: &[&str]) -> Result<String, ProbeError> {
    let _span = debug_span!("subprocess", cmd = %cmd).entered();
    let output = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|_| ProbeError::MetricsUnavailable)?;
    if !output.status.success() {
        return Err(ProbeError::MetricsUnavailable);
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if value.is_empty() {
        Err(ProbeError::MetricsUnavailable)
    } else {
        Ok(value)
    }
}

// ── macOS subprocess wrappers (used by several probes) ───────────────────
/// `sysctl -n <key>`.
#[cfg(target_os = "macos")]
pub(super) fn sysctl(key: &str) -> Result<String, ProbeError> {
    run_command("sysctl", &["-n", key])
}

/// `sw_vers <flag>`, e.g. `-productVersion` / `-buildVersion`.
#[cfg(target_os = "macos")]
pub(super) fn sw_vers(flag: &str) -> Result<String, ProbeError> {
    run_command("sw_vers", &[flag])
}

/// Read a global preference via `defaults read -g <key>`. Returns `None` when the
/// key is unset (the command exits non-zero), mirroring neofetch's fallbacks.
#[cfg(target_os = "macos")]
pub(super) fn defaults_read_global(key: &str) -> Option<String> {
    run_command("defaults", &["read", "-g", key]).ok()
}
