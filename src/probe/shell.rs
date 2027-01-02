//! The user's shell and its version.

use super::{ProbeError, command::run_command};

/// The shell's name and, when it reports one, its version. Asking for the
/// version here, in the parallel probe thread, keeps the renderer from
/// shelling out on its hot path.
pub(super) fn name_and_version() -> Result<(String, Option<String>), ProbeError> {
    let name = name()?;
    let version = shell_version(&name);
    Ok((name, version))
}

/// libmacchina's `shell()` errors on macOS, so derive the name from `$SHELL`
/// like neofetch (`${SHELL##*/}`).
#[cfg(target_os = "macos")]
fn name() -> Result<String, ProbeError> {
    let shell = std::env::var("SHELL").map_err(|_| ProbeError::MetricsUnavailable)?;
    Ok(shell.rsplit('/').next().unwrap_or(&shell).to_string())
}

#[cfg(not(target_os = "macos"))]
fn name() -> Result<String, ProbeError> {
    use crate::readout::traits::{GeneralReadout as _, ShellFormat, ShellKind};

    Ok(super::general_readout()
        .shell(ShellFormat::Relative, ShellKind::Current)?
        .trim()
        .to_string())
}

/// Best-effort shell version (e.g. "5.9") by running `<shell> --version` and
/// taking the first version-looking token.
fn shell_version(name: &str) -> Option<String> {
    let bin = name.rsplit('/').next().unwrap_or(name);
    let out = run_command(bin, &["--version"]).ok()?;
    let line = out.lines().next()?;
    line.split_whitespace()
        .find(|t| t.contains('.') && t.chars().any(|c| c.is_ascii_digit()))
        .map(|t| t.split(['(', '-']).next().unwrap_or(t).to_string())
}
