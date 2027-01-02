//! Versions of installed language toolchains.

use std::process::Command;

use tracing::debug_span;

use super::{ProbeError, command::run_command};

pub(super) fn java() -> Result<String, ProbeError> {
    // java -version writes to stderr
    let _span = debug_span!("subprocess", cmd = "java").entered();
    let output = Command::new("java")
        .arg("-version")
        .output()
        .map_err(|_| ProbeError::MetricsUnavailable)?;
    let version = String::from_utf8_lossy(&output.stderr)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if version.is_empty() {
        return Err(ProbeError::MetricsUnavailable);
    }
    Ok(version)
}

pub(super) fn python() -> Result<String, ProbeError> {
    run_command("python3", &["--version"]).or_else(|_| run_command("python", &["--version"]))
}

pub(super) fn node() -> Result<String, ProbeError> {
    run_command("node", &["--version"])
}

pub(super) fn rust() -> Result<String, ProbeError> {
    run_command("rustc", &["--version"])
}
