//! The readout traits and value types, mirroring the paths and signatures of
//! `libmacchina::traits` for the methods purr calls, so call sites compile
//! unchanged against either implementation.

use std::fmt;

/// Why a readout produced no value.
#[derive(Debug, Clone)]
pub enum ReadoutError {
    /// The metric does not exist on this system (e.g. a battery on a desktop).
    MetricNotAvailable,
    /// The metric is not implemented on this platform.
    NotImplemented,
    /// The metric exists, but reading it failed.
    Other(String),
    /// Reading the metric produced a warning rather than a value.
    Warning(String),
}

impl fmt::Display for ReadoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadoutError::MetricNotAvailable => {
                write!(f, "Metric is not available on this system.")
            }
            ReadoutError::NotImplemented => write!(f, "This metric is not implemented on Linux."),
            ReadoutError::Other(s) | ReadoutError::Warning(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for ReadoutError {}

impl From<std::io::Error> for ReadoutError {
    fn from(e: std::io::Error) -> Self {
        ReadoutError::Other(e.to_string())
    }
}

/// Whether the first battery is charging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryState {
    Charging,
    /// Discharging, or full.
    Discharging,
}

/// Whether [`GeneralReadout::shell`] returns the shell's name or its path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellFormat {
    Relative,
    Absolute,
}

/// Which shell [`GeneralReadout::shell`] reports: the one running purr, or
/// the user's login shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellKind {
    Current,
    Default,
}

/// The package managers whose packages are counted on Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageManager {
    Homebrew,
    Pacman,
    Portage,
    Dpkg,
    Xbps,
    Apk,
    Eopkg,
    Rpm,
    Cargo,
    Flatpak,
    Snap,
    Nix,
}

impl fmt::Display for PackageManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            PackageManager::Homebrew => "Homebrew",
            PackageManager::Pacman => "pacman",
            PackageManager::Portage => "portage",
            PackageManager::Dpkg => "dpkg",
            PackageManager::Xbps => "xbps",
            PackageManager::Apk => "apk",
            PackageManager::Eopkg => "eopkg",
            PackageManager::Rpm => "rpm",
            PackageManager::Cargo => "cargo",
            PackageManager::Flatpak => "flatpak",
            PackageManager::Snap => "snap",
            PackageManager::Nix => "nix",
        })
    }
}

pub trait BatteryReadout {
    fn new() -> Self;
    /// Charge of the first battery, in percent.
    fn percentage(&self) -> Result<u8, ReadoutError>;
    fn status(&self) -> Result<BatteryState, ReadoutError>;
}

pub trait KernelReadout {
    fn new() -> Self;
    /// The kernel release, e.g. `6.9.4-200.fc40.x86_64`.
    fn os_release(&self) -> Result<String, ReadoutError>;
}

pub trait MemoryReadout {
    fn new() -> Self;
    /// Total memory, in KiB.
    fn total(&self) -> Result<u64, ReadoutError>;
    /// Memory in use (total minus available), in KiB.
    fn used(&self) -> Result<u64, ReadoutError>;
}

pub trait NetworkReadout {
    fn new() -> Self;
    /// A local IPv4 address. libmacchina answers only for a named
    /// interface; purr names none, so the Linux readout always errors.
    fn logical_address(&self, interface: Option<&str>) -> Result<String, ReadoutError>;
}

pub trait PackageReadout {
    fn new() -> Self;
    /// Installed package counts, per package manager found on the system.
    fn count_pkgs(&self) -> Vec<(PackageManager, usize)>;
}

pub trait ProductReadout {
    fn new() -> Self;
    fn vendor(&self) -> Result<String, ReadoutError>;
    fn family(&self) -> Result<String, ReadoutError>;
    fn product(&self) -> Result<String, ReadoutError>;
}

pub trait GeneralReadout {
    fn new() -> Self;
    /// The first mode of every connected DRM output, joined with ", ".
    fn resolution(&self) -> Result<String, ReadoutError>;
    fn username(&self) -> Result<String, ReadoutError>;
    fn hostname(&self) -> Result<String, ReadoutError>;
    /// `NAME VERSION` from os-release.
    fn distribution(&self) -> Result<String, ReadoutError>;
    fn desktop_environment(&self) -> Result<String, ReadoutError>;
    fn window_manager(&self) -> Result<String, ReadoutError>;
    /// The name of the first non-shell ancestor of purr's parent process.
    fn terminal(&self) -> Result<String, ReadoutError>;
    fn shell(&self, format: ShellFormat, kind: ShellKind) -> Result<String, ReadoutError>;
    fn cpu_model_name(&self) -> Result<String, ReadoutError>;
    /// The one-minute load average as a percentage of the logical CPUs.
    fn cpu_usage(&self) -> Result<usize, ReadoutError>;
    /// The `cpu cores` field of `/proc/cpuinfo` (cores per package).
    fn cpu_physical_cores(&self) -> Result<usize, ReadoutError>;
    /// Configured logical CPUs.
    fn cpu_cores(&self) -> Result<usize, ReadoutError>;
    /// Seconds since boot.
    fn uptime(&self) -> Result<usize, ReadoutError>;
    /// Unimplemented on Linux; callers fall back to [`Self::distribution`].
    fn os_name(&self) -> Result<String, ReadoutError>;
    fn gpus(&self) -> Result<Vec<String>, ReadoutError>;
}
