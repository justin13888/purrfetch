//! The terminal emulator and its font.

use tracing::debug_span;

use super::{
    ProbeError, general_readout,
    settings::{gsettings_get, parse_ini_key},
};
use crate::readout::traits::GeneralReadout as _;

/// neofetch derives the terminal from `$TERM_PROGRAM` (no version). Fall back
/// to libmacchina, stripping its version suffix, when the variable is unset.
#[cfg(target_os = "macos")]
pub(super) fn name() -> Result<String, ProbeError> {
    match std::env::var("TERM_PROGRAM") {
        Ok(tp) if !tp.is_empty() => Ok(map_terminal(&tp)),
        _ => {
            let t = general_readout().terminal()?.trim().to_string();
            Ok(t.split(" (Version").next().unwrap_or(&t).trim().to_string())
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn name() -> Result<String, ProbeError> {
    Ok(general_readout().terminal()?.trim().to_string())
}

/// Map `$TERM_PROGRAM` to neofetch's terminal name (case preserved for the
/// generic `.app` strip).
#[cfg(any(target_os = "macos", test))]
fn map_terminal(term_program: &str) -> String {
    match term_program {
        "iTerm.app" => "iTerm2".to_string(),
        "Terminal.app" | "Apple_Terminal" => "Apple Terminal".to_string(),
        "Hyper" => "HyperTerm".to_string(),
        other => other.trim_end_matches(".app").to_string(),
    }
}

pub(super) fn font() -> Result<String, ProbeError> {
    let _span = debug_span!("detect_terminal_font").entered();
    let terminal = general_readout()
        .terminal()
        .map_err(|_| ProbeError::MetricsUnavailable)?
        .trim()
        .to_lowercase();

    match terminal.as_str() {
        "gnome-terminal-server" | "gnome-terminal" => {
            // Get the default profile ID then query the font setting
            let profile = gsettings_get("org.gnome.Terminal.ProfilesList", "default")?;
            let schema = format!(
                "org.gnome.Terminal.Legacy.Profile:/org/gnome/terminal/legacy/profiles:/:{}/",
                profile
            );
            // Only use custom font if use-custom-command is false (i.e., custom font is enabled)
            let use_system =
                gsettings_get(&schema, "use-system-font").unwrap_or_else(|_| "true".to_string());
            if use_system == "true" {
                return Err(ProbeError::MetricsUnavailable);
            }
            gsettings_get(&schema, "font")
        }
        "kgx" | "gnome-console" => {
            // GNOME Console uses system font by default; only has a font if customized
            let use_system = gsettings_get("org.gnome.Console", "use-system-font")
                .unwrap_or_else(|_| "true".to_string());
            if use_system == "true" {
                return Err(ProbeError::MetricsUnavailable);
            }
            gsettings_get("org.gnome.Console", "custom-font")
        }
        "alacritty" => {
            let home = std::env::var("HOME").map_err(|_| ProbeError::MetricsUnavailable)?;
            // Try TOML config first, then YAML
            for config_path in &[
                format!("{}/.config/alacritty/alacritty.toml", home),
                format!("{}/.alacritty.toml", home),
                format!("{}/.config/alacritty/alacritty.yml", home),
                format!("{}/.alacritty.yml", home),
            ] {
                let path = std::path::Path::new(config_path);
                if path.exists()
                    && let Ok(family) = parse_ini_key(path, "family")
                {
                    return Ok(family);
                }
            }
            Err(ProbeError::MetricsUnavailable)
        }
        "kitty" => {
            let home = std::env::var("HOME").map_err(|_| ProbeError::MetricsUnavailable)?;
            let config_path = format!("{}/.config/kitty/kitty.conf", home);
            parse_ini_key(std::path::Path::new(&config_path), "font_family")
        }
        _ => Err(ProbeError::MetricsUnavailable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_maps_known_and_strips_app() {
        assert_eq!(map_terminal("iTerm.app"), "iTerm2");
        assert_eq!(map_terminal("Apple_Terminal"), "Apple Terminal");
        assert_eq!(map_terminal("Hyper"), "HyperTerm");
        assert_eq!(map_terminal("ghostty"), "ghostty");
        assert_eq!(map_terminal("WezTerm.app"), "WezTerm"); // case preserved
    }
}
