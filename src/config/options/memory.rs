//! Options for the memory line.

use serde::{Deserialize, Serialize};

probe_options!(
    /// Options for the memory line (`memory_unit`, `memory_percent`).
    MemoryOptions {
        unit: MemoryUnit = MemoryUnit::Mib,
        percent: bool = false,
    }
);

impl MemoryOptions {
    /// Render `used`/`total` (both KiB) in the configured unit, optionally with
    /// a usage percentage.
    pub fn format(&self, used_kib: u64, total_kib: u64) -> String {
        let (used, total, unit) = match self.unit {
            MemoryUnit::Kib => (used_kib as f64, total_kib as f64, "KiB"),
            MemoryUnit::Mib => (used_kib as f64 / 1024.0, total_kib as f64 / 1024.0, "MiB"),
            MemoryUnit::Gib => (
                used_kib as f64 / 1_048_576.0,
                total_kib as f64 / 1_048_576.0,
                "GiB",
            ),
        };
        let mut s = match self.unit {
            MemoryUnit::Gib => format!("{used:.2}{unit} / {total:.2}{unit}"),
            _ => format!(
                "{}{unit} / {}{unit}",
                used.round() as u64,
                total.round() as u64
            ),
        };
        if self.percent && total_kib > 0 {
            let pct = (used_kib as f64 / total_kib as f64 * 100.0).round() as u64;
            s.push_str(&format!(" ({pct}%)"));
        }
        s
    }
}

/// Memory size unit (`memory_unit`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemoryUnit {
    Kib,
    #[default]
    Mib,
    Gib,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_units_and_percent() {
        let mut o = MemoryOptions::with_label("Memory");
        assert_eq!(o.format(1024 * 1024, 2 * 1024 * 1024), "1024MiB / 2048MiB");
        o.percent = true;
        assert_eq!(
            o.format(1024 * 1024, 2 * 1024 * 1024),
            "1024MiB / 2048MiB (50%)"
        );
        o.unit = MemoryUnit::Gib;
        o.percent = false;
        assert_eq!(o.format(1024 * 1024, 2 * 1024 * 1024), "1.00GiB / 2.00GiB");
    }
}
