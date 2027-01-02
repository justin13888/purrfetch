//! The displays' resolution.

use super::{ProbeError, general_readout};

pub(super) fn resolution() -> Result<String, ProbeError> {
    use crate::readout::traits::GeneralReadout as _;

    let raw = general_readout().resolution()?;
    // macOS: neofetch shows only the logical/scaled resolution (e.g.
    // "1728x1117"), no native-mode or refresh-rate suffix.
    #[cfg(target_os = "macos")]
    let raw = scaled_resolution(&raw);
    Ok(raw)
}

// ── Pure, unit-testable parsers (no platform calls) ──────────────────────
/// Reduce libmacchina's resolution string to neofetch's logical resolution:
/// "3456x2234@120fps (as 1728x1117)" -> "1728x1117"; a plain "1920x1080" is
/// passed through; multiple (newline-separated) displays rejoin with ", ".
#[cfg(any(target_os = "macos", test))]
fn scaled_resolution(raw: &str) -> String {
    raw.lines()
        .map(|seg| {
            let seg = seg.trim();
            if let Some(start) = seg.find("(as ") {
                let rest = &seg[start + 4..];
                rest.split(')').next().unwrap_or(rest).trim().to_string()
            } else {
                seg.split('@').next().unwrap_or(seg).trim().to_string()
            }
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolution_reduces_to_scaled() {
        assert_eq!(
            scaled_resolution("3456x2234@120fps (as 1728x1117)"),
            "1728x1117"
        );
    }

    #[test]
    fn resolution_plain_passthrough_and_at_strip() {
        assert_eq!(scaled_resolution("1920x1080"), "1920x1080");
        assert_eq!(scaled_resolution("1920x1080@60fps"), "1920x1080");
    }

    #[test]
    fn resolution_joins_multiple_displays() {
        assert_eq!(
            scaled_resolution("3456x2234@120fps (as 1728x1117)\n2560x1440@60fps"),
            "1728x1117, 2560x1440"
        );
    }
}
