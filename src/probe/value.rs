//! What a probe gathered, before the config decides how to show it.

use std::path::PathBuf;

use super::{ProbeError, cpu::format_cpu};
use crate::config::{
    CpuOptions, DeOptions, DiskOptions, DistroOptions, GpuOptions, KernelOptions, MemoryOptions,
    PackagesOptions, ShellOptions, UptimeOptions,
};

// TODO: Complete the rest of doc comments for this enum vv
pub enum ProbeValue {
    /// Hostname (username@hostname)
    /// e.g. ("justin13888", "purr")
    Host(String, String),
    /// e.g. "Ubuntu 22.04.4 LTS (Jammy Jellyfish)"
    OS(String),
    /// OS Distribution
    /// E.g.
    Distro(String),
    /// Model
    // (Vendor, Product)
    /// e.g. ("Dell Inc.", "XPS 15 9510")
    Model(String, String),
    /// e.g. "6.8.4-cachyos"
    Kernel(String),
    /// Uptime in seconds
    /// E.g. 123
    Uptime(usize),
    /// Number of packages installed
    /// Vec<(package manager, count)>
    /// E.g. [("dpkg", 123)]
    Packages(Vec<(String, usize)>),
    /// E.g. "zsh 5.8.1"
    /// Shell name + optional version, e.g. ("zsh", Some("5.9")).
    Shell(String, Option<String>),
    /// E.g. "vim 8.2" // TODO: CHECK THIS example
    Editor(String),
    /// E.g. "1920x1080"
    Resolution(String),
    /// E.g. "GNOME", "hyprland", "Fluent" (Windows)
    /// Desktop environment name + optional version, e.g. ("GNOME", Some("46.0")).
    DE(String, Option<String>),
    /// E.g. "Mutter"
    WM(String),
    /// E.g. "Adwaita" // TODO: CHECK
    WMTheme(String),
    /// E.g. "Adwaita-dark" // TODO: CHECK
    Theme(String),
    Icons(String),
    Cursor(String),
    Terminal(String),
    TerminalFont(String),
    /// E.g. "Intel Core i7-11800H"
    CPU(String),
    /// E.g. "NVIDIA GeForce RTX 4090", "Intel(R) UHD Graphics"
    GPU(String),
    /// Amount of memory (in MiB)
    /// (used, total)
    /// E.g. (46863, 64290)
    Memory(u64, u64),
    Network(String),
    Bluetooth(String),
    BIOS(String),
    /// E.g. "bochs-drm"
    GPUDriver(String),
    /// CPU usage percentage
    /// E.g. 12
    CPUUsage(usize),
    /// Disk usage (in bytes)
    /// (mountpoint, device name, used, total)
    Disk(PathBuf, String, u64, u64),
    /// Battery percentage
    /// E.g. 86
    Battery(u8), // TODO: CHECK
    PowerAdapter(String), // TODO: CHECK
    Font(String),
    Song(String),
    LocalIP(String),  // TODO: CHECK
    PublicIP(String), // TODO: CHECK
    /// List of users
    Users(Vec<String>),
    /// E.g. "en_US.UTF-8"
    Locale(String),
    /// Java version
    /// E.g. "OpenJDK 11.0.12"
    Java(String),
    /// Python version
    /// E.g. "Python 3.9.7"
    Python(String),
    /// NodeJS version
    /// E.g. "20.9.0"
    Node(String),
    /// Rust version
    /// E.g. "rustc 1.57.0"
    Rust(String),
}

impl ProbeValue {
    /// Render this probe value to its default display string (option-free).
    ///
    /// This is the baseline rendering shared by every renderer. Option-aware
    /// formatting (memory units, uptime shorthand, …) layers on top of this in
    /// the config layer; this remains the fallback and the machine-readable form.
    pub fn format(&self) -> String {
        match self {
            ProbeValue::Host(username, hostname) => format!("{}@{}", username, hostname),
            ProbeValue::OS(os) => DistroOptions::default().format(os),
            ProbeValue::Distro(distro) => distro.to_string(),
            ProbeValue::Model(vendor, product) => {
                // macOS supplies no vendor (just the model identifier).
                if vendor.is_empty() {
                    product.to_string()
                } else {
                    format!("{} {}", vendor, product)
                }
            }
            ProbeValue::Kernel(kernel) => KernelOptions::default().format(kernel),
            ProbeValue::Uptime(uptime) => UptimeOptions::default().format(*uptime),
            ProbeValue::Packages(counts) => PackagesOptions::default().format(counts),
            ProbeValue::Shell(name, version) => {
                ShellOptions::default().format(name, version.as_deref())
            }
            ProbeValue::Editor(editor) => editor.to_string(),
            ProbeValue::Resolution(resolution) => resolution.to_string(),
            ProbeValue::DE(name, version) => DeOptions::default().format(name, version.as_deref()),
            ProbeValue::WM(wm) => wm.to_string(),
            ProbeValue::WMTheme(wm_theme) => wm_theme.to_string(),
            ProbeValue::Theme(theme) => theme.to_string(),
            ProbeValue::Icons(icons) => icons.to_string(),
            ProbeValue::Cursor(cursor) => cursor.to_string(),
            ProbeValue::Terminal(terminal) => terminal.to_string(),
            ProbeValue::TerminalFont(terminal_font) => terminal_font.to_string(),
            ProbeValue::CPU(cpu) => format_cpu(cpu, &CpuOptions::default()),
            ProbeValue::GPU(gpu) => GpuOptions::default().format(gpu),
            ProbeValue::Memory(used, total) => MemoryOptions::default().format(*used, *total),
            ProbeValue::Network(network) => network.to_string(),
            ProbeValue::Bluetooth(bluetooth) => bluetooth.to_string(),
            ProbeValue::BIOS(bios) => bios.to_string(),
            ProbeValue::GPUDriver(gpu_driver) => gpu_driver.to_string(),
            ProbeValue::CPUUsage(cpu_usage) => format!("{}%", cpu_usage),
            ProbeValue::Disk(mount, name, used, total) => {
                DiskOptions::default().format(mount, name, *used, *total)
            }
            ProbeValue::Battery(battery) => battery.to_string(),
            ProbeValue::PowerAdapter(power_adapter) => power_adapter.to_string(),
            ProbeValue::Font(font) => font.to_string(),
            ProbeValue::Song(song) => song.to_string(),
            ProbeValue::LocalIP(local_ip) => local_ip.to_string(),
            ProbeValue::PublicIP(public_ip) => public_ip.to_string(),
            ProbeValue::Users(users) => users.join(", "),
            ProbeValue::Locale(locale) => locale.to_string(),
            ProbeValue::Java(java) => java.to_string(),
            ProbeValue::Node(node) => node.to_string(),
            ProbeValue::Python(python) => python.to_string(),
            ProbeValue::Rust(rust) => rust.to_string(),
        }
    }
}

pub enum ProbeResultValue {
    Single(ProbeValue),
    Multiple(Vec<ProbeValue>),
}

impl From<ProbeValue> for ProbeResultValue {
    fn from(value: ProbeValue) -> Self {
        ProbeResultValue::Single(value)
    }
}

impl From<Vec<ProbeValue>> for ProbeResultValue {
    fn from(values: Vec<ProbeValue>) -> Self {
        ProbeResultValue::Multiple(values)
    }
}

pub type ProbeResult = Result<ProbeResultValue, ProbeError>;

pub type ProbeResultFunction = Box<dyn Fn() -> ProbeResult + Send + Sync>;

pub type ProbeList = Vec<(String, ProbeResultFunction)>;
