//! Options for the uptime line.

use serde::{Deserialize, Serialize};

probe_options!(
    /// Options for the uptime line (`uptime_shorthand`).
    UptimeOptions {
        format: UptimeFormat = UptimeFormat::On
    }
);

impl UptimeOptions {
    /// Render `secs` of uptime in the configured verbosity.
    pub fn format(&self, secs: usize) -> String {
        let days = secs / 86400;
        let hours = (secs % 86400) / 3600;
        let mins = (secs % 3600) / 60;
        let s = secs % 60;
        match self.format {
            UptimeFormat::Tiny => {
                let mut parts = Vec::new();
                if days > 0 {
                    parts.push(format!("{days}d"));
                }
                if hours > 0 {
                    parts.push(format!("{hours}h"));
                }
                if mins > 0 {
                    parts.push(format!("{mins}m"));
                }
                if parts.is_empty() {
                    parts.push(format!("{s}s"));
                }
                parts.join(" ")
            }
            UptimeFormat::On => uptime_words(days, hours, mins, s, "min", "sec"),
            UptimeFormat::Off => uptime_words(days, hours, mins, s, "minute", "second"),
        }
    }
}

/// Uptime verbosity (`uptime_shorthand`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UptimeFormat {
    #[default]
    On,
    Tiny,
    Off,
}

/// Build neofetch's worded uptime ("1 day, 9 hours, 22 mins"), with the
/// minute/second words parameterized for the `on`/`off` shorthand.
///
/// Like neofetch, each of day/hour/min is hidden individually when zero (so an
/// exact-hour uptime reads "9 hours", not "9 hours, 0 mins"), falling back to
/// seconds only when day, hour and minute are all zero.
fn uptime_words(
    days: usize,
    hours: usize,
    mins: usize,
    secs: usize,
    min_word: &str,
    sec_word: &str,
) -> String {
    let unit = |n: usize, word: &str| {
        if n == 1 {
            format!("{n} {word}")
        } else {
            format!("{n} {word}s")
        }
    };
    let mut parts = Vec::with_capacity(3);
    if days > 0 {
        parts.push(unit(days, "day"));
    }
    if hours > 0 {
        parts.push(unit(hours, "hour"));
    }
    if mins > 0 {
        parts.push(unit(mins, min_word));
    }
    if parts.is_empty() {
        return unit(secs, sec_word);
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uptime_formats() {
        let secs = 86400 + 9 * 3600 + 22 * 60;
        let on = UptimeOptions {
            format: UptimeFormat::On,
            ..Default::default()
        };
        let off = UptimeOptions {
            format: UptimeFormat::Off,
            ..Default::default()
        };
        let tiny = UptimeOptions {
            format: UptimeFormat::Tiny,
            ..Default::default()
        };
        assert_eq!(on.format(secs), "1 day, 9 hours, 22 mins");
        assert_eq!(off.format(secs), "1 day, 9 hours, 22 minutes");
        assert_eq!(tiny.format(secs), "1d 9h 22m");

        // Zero-valued fields are hidden individually (neofetch parity), rather
        // than rendered as "0 hours" / "0 mins".
        assert_eq!(on.format(2 * 86400 + 5 * 60), "2 days, 5 mins");
        assert_eq!(on.format(9 * 3600), "9 hours");
        assert_eq!(on.format(86400 + 3 * 3600), "1 day, 3 hours");
        assert_eq!(tiny.format(2 * 86400 + 5 * 60), "2d 5m");
        // All of day/hour/min zero -> seconds fallback.
        assert_eq!(on.format(45), "45 secs");
        assert_eq!(off.format(45), "45 seconds");
    }
}
