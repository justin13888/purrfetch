//! Options for the packages line.

use serde::{Deserialize, Serialize};

probe_options!(
    /// Options for the packages line (`package_managers`).
    PackagesOptions {
        display: PackageDisplay = PackageDisplay::On
    }
);

impl PackagesOptions {
    /// Render package `counts` per the `package_managers` verbosity: per-manager
    /// breakdown (on), total with manager names (tiny), or bare total (off).
    pub fn format(&self, counts: &[(String, usize)]) -> String {
        let total: usize = counts.iter().map(|(_, c)| c).sum();
        match self.display {
            PackageDisplay::On => counts
                .iter()
                .map(|(m, c)| format!("{c} ({m})"))
                .collect::<Vec<_>>()
                .join(", "),
            PackageDisplay::Tiny => {
                let names = counts
                    .iter()
                    .map(|(m, _)| m.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{total} ({names})")
            }
            PackageDisplay::Off => total.to_string(),
        }
    }
}

/// Package-list verbosity (`package_managers`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageDisplay {
    #[default]
    On,
    Tiny,
    Off,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages_display_modes() {
        let counts = vec![
            ("rpm".to_string(), 1998usize),
            ("cargo".to_string(), 55),
            ("flatpak".to_string(), 69),
        ];
        let on = PackagesOptions {
            display: PackageDisplay::On,
            ..Default::default()
        };
        assert_eq!(on.format(&counts), "1998 (rpm), 55 (cargo), 69 (flatpak)");
        let tiny = PackagesOptions {
            display: PackageDisplay::Tiny,
            ..Default::default()
        };
        assert_eq!(tiny.format(&counts), "2122 (rpm, cargo, flatpak)");
        let off = PackagesOptions {
            display: PackageDisplay::Off,
            ..Default::default()
        };
        assert_eq!(off.format(&counts), "2122");
    }
}
