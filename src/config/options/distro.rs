//! Options for the OS line.

use serde::{Deserialize, Serialize};

probe_options!(
    /// Options for the OS/distro line (`distro_shorthand`, `os_arch`).
    DistroOptions {
        shorthand: Shorthand = Shorthand::Off,
        os_arch: bool = true,
    }
);

impl DistroOptions {
    /// Render the OS/distro `name`, applying `distro_shorthand` and appending
    /// the machine architecture when `os_arch` is on.
    pub fn format(&self, name: &str) -> String {
        let mut s = match self.shorthand {
            Shorthand::Off => name.to_string(),
            // Drop a trailing parenthetical (codename), e.g.
            // "Fedora Linux 44 (Silverblue)" -> "Fedora Linux 44".
            Shorthand::On => name.split('(').next().unwrap_or(name).trim().to_string(),
            // Just the distro name (first token), e.g. "Fedora".
            Shorthand::Tiny => name.split_whitespace().next().unwrap_or(name).to_string(),
        };
        if self.os_arch {
            s.push(' ');
            s.push_str(os_arch_str());
        }
        s
    }
}

/// Distro-name verbosity (`distro_shorthand`). neofetch defaults to off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shorthand {
    On,
    Tiny,
    #[default]
    Off,
}

/// Architecture string with neofetch's (`uname -m`) naming, which differs from
/// Rust's target arch on macOS (`arm64`, not `aarch64`).
fn os_arch_str() -> &'static str {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "arm64"
    }
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    {
        std::env::consts::ARCH
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distro_arch_and_shorthand() {
        let full = DistroOptions {
            shorthand: Shorthand::Off,
            os_arch: false,
            ..Default::default()
        };
        assert_eq!(
            full.format("Fedora Linux 44 (Silverblue)"),
            "Fedora Linux 44 (Silverblue)"
        );
        let on = DistroOptions {
            shorthand: Shorthand::On,
            os_arch: false,
            ..Default::default()
        };
        assert_eq!(on.format("Fedora Linux 44 (Silverblue)"), "Fedora Linux 44");
        let tiny = DistroOptions {
            shorthand: Shorthand::Tiny,
            os_arch: false,
            ..Default::default()
        };
        assert_eq!(tiny.format("Fedora Linux 44 (Silverblue)"), "Fedora");
    }
}
