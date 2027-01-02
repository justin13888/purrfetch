//! Themes, icons, and the interface font.

use super::{
    ProbeError,
    settings::{gsettings_get, gtk3_setting},
};

/// "<accent> (<interface style>)", e.g. "Blue (Dark)", from the global
/// AppleAccentColor / AppleInterfaceStyle preferences.
#[cfg(target_os = "macos")]
pub(super) fn wm_theme() -> Result<String, ProbeError> {
    use super::command::defaults_read_global;

    let style = defaults_read_global("AppleInterfaceStyle").unwrap_or_else(|| "Light".to_string());
    let accent = map_accent(defaults_read_global("AppleAccentColor").as_deref());
    Ok(format!("{accent} ({style})"))
}

/// GNOME's window-manager theme, falling back to the GTK 3 theme.
#[cfg(not(target_os = "macos"))]
pub(super) fn wm_theme() -> Result<String, ProbeError> {
    gsettings_get("org.gnome.desktop.wm.preferences", "theme")
        .or_else(|_| gtk3_setting("gtk-theme-name"))
}

/// The GTK theme, tagged with the GTK versions it applies to.
pub(super) fn gtk_theme() -> Result<String, ProbeError> {
    gtk_style("gtk-theme", "gtk-theme-name")
}

/// The GTK icon theme, tagged with the GTK versions it applies to.
pub(super) fn icons() -> Result<String, ProbeError> {
    gtk_style("icon-theme", "gtk-icon-theme-name")
}

/// The interface font: GNOME's, falling back to GTK 3's.
pub(super) fn font() -> Result<String, ProbeError> {
    gsettings_get("org.gnome.desktop.interface", "font-name")
        .or_else(|_| gtk3_setting("gtk-font-name"))
}

/// Resolve a GTK theme/icon setting and append neofetch's `[GTK…]` version tag
/// (`get_style` with the default `gtk_shorthand=off`). GNOME-style DEs expose a
/// single value via gsettings that neofetch treats as both GTK2 and GTK3
/// (`[GTK2/3]`); the gtk-3.0 ini fallback yields `[GTK3]`.
fn gtk_style(gsettings_key: &str, ini_key: &str) -> Result<String, ProbeError> {
    if let Ok(v) = gsettings_get("org.gnome.desktop.interface", gsettings_key) {
        return Ok(with_gtk_tag(&v, true));
    }
    Ok(with_gtk_tag(&gtk3_setting(ini_key)?, false))
}

/// Append the GTK version tag: `[GTK2/3]` when the value came from gsettings,
/// else `[GTK3]`.
fn with_gtk_tag(value: &str, from_gsettings: bool) -> String {
    let tag = if from_gsettings { "[GTK2/3]" } else { "[GTK3]" };
    format!("{value} {tag}")
}

/// Map a macOS `AppleAccentColor` value to neofetch's colour name.
#[cfg(any(target_os = "macos", test))]
fn map_accent(value: Option<&str>) -> &'static str {
    match value.map(str::trim) {
        Some("-1") => "Graphite",
        Some("0") => "Red",
        Some("1") => "Orange",
        Some("2") => "Yellow",
        Some("3") => "Green",
        Some("5") => "Purple",
        Some("6") => "Pink",
        _ => "Blue",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gtk_theme_tags() {
        // gsettings source -> [GTK2/3] (GNOME), ini fallback -> [GTK3].
        assert_eq!(with_gtk_tag("Adwaita", true), "Adwaita [GTK2/3]");
        assert_eq!(with_gtk_tag("Arc-Dark", false), "Arc-Dark [GTK3]");
    }

    #[test]
    fn accent_maps_to_neofetch_names() {
        assert_eq!(map_accent(None), "Blue"); // AppleAccentColor unset
        assert_eq!(map_accent(Some("-1")), "Graphite");
        assert_eq!(map_accent(Some("3")), "Green");
        assert_eq!(map_accent(Some("4")), "Blue"); // 4 (blue) falls through
    }
}
