//! The text colours of the info block.

use crate::term::Color;

/// Resolved text colours for the six neofetch slots.
pub(super) struct ResolvedColors {
    pub(super) title: Color,
    pub(super) at: Color,
    pub(super) underline: Color,
    pub(super) subtitle: Color,
    pub(super) colon: Color,
    pub(super) info: Color,
}

/// Resolve the configured `colors` slots against the distro logo `palette` and
/// its `primary` tint. Empty `colors` reproduces neofetch's `set_text_colors`
/// distro defaults: the title in the logo colour (c1), the subtitle labels in
/// the logo's second colour (c2), and the `@`, underline, colon and values all
/// in the terminal's default foreground.
pub(super) fn resolve_colors(colors: &[u8], palette: &[u8; 6], primary: Color) -> ResolvedColors {
    if colors.is_empty() {
        // neofetch sets subtitle=color(c2), but with c2==7 -> c1 (primary) and
        // c2==8 -> reset; everything besides title and subtitle is terminal fg.
        let subtitle = match palette[1] {
            7 => primary,
            8 => Color::Reset,
            c => Color::AnsiValue(c),
        };
        return ResolvedColors {
            title: primary,
            at: Color::Reset,
            underline: Color::Reset,
            subtitle,
            colon: Color::Reset,
            info: Color::Reset,
        };
    }
    let slot = |i: usize| {
        colors
            .get(i)
            .map(|&c| Color::AnsiValue(c))
            .unwrap_or(primary)
    };
    ResolvedColors {
        title: slot(0),
        at: slot(1),
        underline: slot(2),
        subtitle: slot(3),
        colon: slot(4),
        info: slot(5),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distro_default_colors_match_neofetch() {
        let primary = Color::AnsiValue(12);
        // Fedora-like [12, 7, …]: title=c1 tint, subtitle (c2==7) -> primary,
        // and @/underline/colon/info in the terminal's default foreground.
        let c = resolve_colors(&[], &[12, 7, 12, 12, 12, 12], primary);
        assert_eq!(c.title, primary);
        assert_eq!(c.subtitle, primary);
        assert_eq!(c.at, Color::Reset);
        assert_eq!(c.underline, Color::Reset);
        assert_eq!(c.colon, Color::Reset);
        assert_eq!(c.info, Color::Reset);

        // Distinct c2 (macOS-like [2, 3, …]) -> subtitle is that colour.
        let c = resolve_colors(&[], &[2, 3, 1, 1, 5, 4], Color::AnsiValue(2));
        assert_eq!(c.subtitle, Color::AnsiValue(3));

        // c2 == 8 -> subtitle resets to the terminal foreground.
        let c = resolve_colors(&[], &[7, 8, 3, 7, 7, 7], primary);
        assert_eq!(c.subtitle, Color::Reset);
    }

    #[test]
    fn explicit_colors_fill_all_six_slots() {
        let c = resolve_colors(&[1, 2, 3, 4, 5, 6], &[7; 6], Color::AnsiValue(12));
        assert_eq!(c.title, Color::AnsiValue(1));
        assert_eq!(c.at, Color::AnsiValue(2));
        assert_eq!(c.underline, Color::AnsiValue(3));
        assert_eq!(c.subtitle, Color::AnsiValue(4));
        assert_eq!(c.colon, Color::AnsiValue(5));
        assert_eq!(c.info, Color::AnsiValue(6));
    }
}
