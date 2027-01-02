//! The desktop environment and window manager.

use super::{ProbeError, command::run_command, general_readout};
use crate::readout::traits::GeneralReadout as _;

/// The desktop environment's name and, when it reports one, its version.
pub(super) fn environment() -> Result<(String, Option<String>), ProbeError> {
    let name = general_readout().desktop_environment()?;
    let version = de_version(&name);
    Ok((name, version))
}

/// Best-effort desktop-environment version, mirroring neofetch's per-DE
/// `--version` commands and taking the trailing version token.
fn de_version(de: &str) -> Option<String> {
    let (bin, arg) = if de.starts_with("Plasma") || de.contains("KDE") {
        ("plasmashell", "--version")
    } else if de.starts_with("MATE") {
        ("mate-session", "--version")
    } else if de.starts_with("Xfce") {
        ("xfce4-session", "--version")
    } else if de.starts_with("GNOME") {
        ("gnome-shell", "--version")
    } else if de.starts_with("Cinnamon") {
        ("cinnamon", "--version")
    } else if de.starts_with("Budgie") {
        ("budgie-desktop", "--version")
    } else if de.starts_with("LXQt") {
        ("lxqt-session", "--version")
    } else {
        return None;
    };
    let out = run_command(bin, &[arg]).ok()?;
    let line = out.lines().next()?;
    // Strip a trailing "(...)" then take the last whitespace token, like neofetch.
    let cleaned = line.split('(').next().unwrap_or(line).trim();
    cleaned
        .split_whitespace()
        .next_back()
        .map(|s| s.trim_matches('"').to_string())
        .filter(|s| !s.is_empty())
}

/// The running window manager, under neofetch's name for it. On Linux the
/// session type picks the method; see `linux::wm`.
pub(super) fn window_manager() -> Result<String, ProbeError> {
    Ok(normalize_wm(&general_readout().window_manager()?))
}

/// Apply neofetch's window-manager renames (`*GNOME*Shell*` -> "Mutter",
/// `*WINDOWMAKER*` -> "wmaker"). Done case-insensitively so the lowercase
/// process name "gnome-shell" maps to "Mutter" like neofetch.
fn normalize_wm(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower.contains("gnome") && lower.contains("shell") {
        "Mutter".to_string()
    } else if lower.contains("windowmaker") {
        "wmaker".to_string()
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wm_renames_match_neofetch() {
        // The process name "gnome-shell" -> "Mutter".
        assert_eq!(normalize_wm("gnome-shell"), "Mutter");
        assert_eq!(normalize_wm("GNOME Shell"), "Mutter");
        assert_eq!(normalize_wm("WindowMaker"), "wmaker");
        // Other WMs pass through untouched.
        assert_eq!(normalize_wm("sway"), "sway");
        assert_eq!(normalize_wm("KWin"), "KWin");
    }
}
