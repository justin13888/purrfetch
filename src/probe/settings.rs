//! Desktop settings: GSettings and INI-style config files.

use std::{
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
    process::Command,
};

use tracing::debug_span;

use super::ProbeError;

/// Run `gsettings get <schema> <key>` and return the trimmed output with surrounding quotes removed.
pub(super) fn gsettings_get(schema: &str, key: &str) -> Result<String, ProbeError> {
    let _span = debug_span!("subprocess", cmd = "gsettings").entered();
    let output = Command::new("gsettings")
        .args(["get", schema, key])
        .output()
        .map_err(|_| ProbeError::MetricsUnavailable)?;
    if !output.status.success() {
        return Err(ProbeError::MetricsUnavailable);
    }
    let value = String::from_utf8_lossy(&output.stdout)
        .trim()
        .trim_matches('\'')
        .to_string();
    if value.is_empty() {
        return Err(ProbeError::MetricsUnavailable);
    }
    Ok(value)
}

/// Parse a key from an INI-style config file (searches all sections).
pub(super) fn parse_ini_key(path: &Path, key: &str) -> Result<String, ProbeError> {
    let _span = debug_span!("parse_ini_key", path = %path.display(), key).entered();
    let file = File::open(path).map_err(|_| ProbeError::MetricsUnavailable)?;
    let needle = format!("{}=", key);
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if let Some(value) = trimmed.strip_prefix(&needle) {
            let v = value.trim().to_string();
            if !v.is_empty() {
                return Ok(v);
            }
        }
    }
    Err(ProbeError::MetricsUnavailable)
}

/// A key from the user's GTK 3 `settings.ini`.
pub(super) fn gtk3_setting(key: &str) -> Result<String, ProbeError> {
    let home = std::env::var("HOME").map_err(|_| ProbeError::MetricsUnavailable)?;
    parse_ini_key(
        Path::new(&format!("{home}/.config/gtk-3.0/settings.ini")),
        key,
    )
}
