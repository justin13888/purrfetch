//! Which metrics to show, in what order, and with which options.

use serde::{Deserialize, Serialize};

use super::options::{
    CpuOptions, DeOptions, DiskOptions, DistroOptions, GpuOptions, KernelOptions, LabeledOptions,
    MemoryOptions, PackagesOptions, ResolutionOptions, ShellOptions, SongOptions, UptimeOptions,
};
use crate::probe::{ProbeResultFunction, ProbeType, ProbeValue};

/// Probe config. Each variant selects a metric and carries its display label
/// plus any neofetch-style options. Refer to [`ProbeValue`] for what each
/// metric corresponds to.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum ProbeConfig {
    Host(LabeledOptions),
    OS(DistroOptions),
    Model(LabeledOptions),
    Kernel(KernelOptions),
    Distro(LabeledOptions),
    Uptime(UptimeOptions),
    Packages(PackagesOptions),
    Shell(ShellOptions),
    Editor(LabeledOptions),
    Resolution(ResolutionOptions),
    DE(DeOptions),
    WM(LabeledOptions),
    WMTheme(LabeledOptions),
    Theme(LabeledOptions),
    Icons(LabeledOptions),
    Cursor(LabeledOptions),
    Terminal(LabeledOptions),
    TerminalFont(LabeledOptions),
    CPU(CpuOptions),
    GPU(GpuOptions),
    Memory(MemoryOptions),
    Network(LabeledOptions),
    Bluetooth(LabeledOptions),
    BIOS(LabeledOptions),

    GPUDriver(LabeledOptions),
    CPUUsage(LabeledOptions),
    Disk(DiskOptions),
    Battery(LabeledOptions),
    PowerAdapter(LabeledOptions),
    Font(LabeledOptions),
    Song(SongOptions),
    LocalIP(LabeledOptions),
    PublicIP(LabeledOptions),
    Users(LabeledOptions),
    Locale(LabeledOptions),

    Java(LabeledOptions),
    Python(LabeledOptions),
    Node(LabeledOptions),
    Rust(LabeledOptions),
}

impl ProbeConfig {
    /// Default config enabling all probes (the `--all` preset).
    pub fn default_all() -> Vec<Self> {
        vec![
            Self::OS(DistroOptions::with_label("OS")),
            Self::Model(LabeledOptions::with_label("Host")),
            Self::Kernel(KernelOptions::with_label("Kernel")),
            Self::Uptime(UptimeOptions::with_label("Uptime")),
            Self::Packages(PackagesOptions::with_label("Packages")),
            Self::Shell(ShellOptions::with_label("Shell")),
            Self::Editor(LabeledOptions::with_label("Editor")),
            Self::Resolution(ResolutionOptions::with_label("Resolution")),
            Self::DE(DeOptions::with_label("DE")),
            Self::WM(LabeledOptions::with_label("WM")),
            Self::WMTheme(LabeledOptions::with_label("WM Theme")),
            Self::Theme(LabeledOptions::with_label("Theme")),
            Self::Icons(LabeledOptions::with_label("Icons")),
            Self::Cursor(LabeledOptions::with_label("Cursor")),
            Self::Terminal(LabeledOptions::with_label("Terminal")),
            Self::TerminalFont(LabeledOptions::with_label("Terminal Font")),
            Self::CPU(CpuOptions::with_label("CPU")),
            Self::GPU(GpuOptions::with_label("GPU")),
            Self::Memory(MemoryOptions::with_label("Memory")),
            Self::Network(LabeledOptions::with_label("Network")),
            Self::Bluetooth(LabeledOptions::with_label("Bluetooth")),
            Self::BIOS(LabeledOptions::with_label("BIOS")),
            Self::GPUDriver(LabeledOptions::with_label("GPU Driver")),
            Self::CPUUsage(LabeledOptions::with_label("CPU Usage")),
            Self::Disk(DiskOptions::with_label("Disk")),
            Self::Battery(LabeledOptions::with_label("Battery")),
            Self::PowerAdapter(LabeledOptions::with_label("Power Adapter")),
            Self::Font(LabeledOptions::with_label("Font")),
            Self::Song(SongOptions::with_label("Song")),
            Self::LocalIP(LabeledOptions::with_label("Local IP")),
            Self::PublicIP(LabeledOptions::with_label("Public IP")),
            Self::Users(LabeledOptions::with_label("Users")),
            Self::Locale(LabeledOptions::with_label("Locale")),
            Self::Java(LabeledOptions::with_label("Java")),
            Self::Python(LabeledOptions::with_label("Python")),
            Self::Node(LabeledOptions::with_label("Node")),
            Self::Rust(LabeledOptions::with_label("Rust")),
        ]
    }

    /// Default config replicating neofetch's default info block.
    pub fn default_neofetch() -> Vec<Self> {
        vec![
            Self::OS(DistroOptions::with_label("OS")),
            Self::Model(LabeledOptions::with_label("Host")),
            Self::Kernel(KernelOptions::with_label("Kernel")),
            Self::Uptime(UptimeOptions::with_label("Uptime")),
            Self::Packages(PackagesOptions::with_label("Packages")),
            Self::Shell(ShellOptions::with_label("Shell")),
            Self::Resolution(ResolutionOptions::with_label("Resolution")),
            Self::DE(DeOptions::with_label("DE")),
            Self::WM(LabeledOptions::with_label("WM")),
            Self::WMTheme(LabeledOptions::with_label("WM Theme")),
            Self::Theme(LabeledOptions::with_label("Theme")),
            Self::Icons(LabeledOptions::with_label("Icons")),
            Self::Terminal(LabeledOptions::with_label("Terminal")),
            Self::TerminalFont(LabeledOptions::with_label("Terminal Font")),
            Self::CPU(CpuOptions::with_label("CPU")),
            Self::GPU(GpuOptions::with_label("GPU")),
            Self::Memory(MemoryOptions::with_label("Memory")),
        ]
    }

    /// Display label for this probe.
    pub fn label(&self) -> &str {
        match self {
            Self::Host(o) => &o.label,
            Self::OS(o) => &o.label,
            Self::Model(o) => &o.label,
            Self::Kernel(o) => &o.label,
            Self::Distro(o) => &o.label,
            Self::Uptime(o) => &o.label,
            Self::Packages(o) => &o.label,
            Self::Shell(o) => &o.label,
            Self::Editor(o) => &o.label,
            Self::Resolution(o) => &o.label,
            Self::DE(o) => &o.label,
            Self::WM(o) => &o.label,
            Self::WMTheme(o) => &o.label,
            Self::Theme(o) => &o.label,
            Self::Icons(o) => &o.label,
            Self::Cursor(o) => &o.label,
            Self::Terminal(o) => &o.label,
            Self::TerminalFont(o) => &o.label,
            Self::CPU(o) => &o.label,
            Self::GPU(o) => &o.label,
            Self::Memory(o) => &o.label,
            Self::Network(o) => &o.label,
            Self::Bluetooth(o) => &o.label,
            Self::BIOS(o) => &o.label,
            Self::GPUDriver(o) => &o.label,
            Self::CPUUsage(o) => &o.label,
            Self::Disk(o) => &o.label,
            Self::Battery(o) => &o.label,
            Self::PowerAdapter(o) => &o.label,
            Self::Font(o) => &o.label,
            Self::Song(o) => &o.label,
            Self::LocalIP(o) => &o.label,
            Self::PublicIP(o) => &o.label,
            Self::Users(o) => &o.label,
            Self::Locale(o) => &o.label,
            Self::Java(o) => &o.label,
            Self::Python(o) => &o.label,
            Self::Node(o) => &o.label,
            Self::Rust(o) => &o.label,
        }
    }

    /// Stable machine-readable key for this probe (used by JSON output).
    pub fn id(&self) -> &'static str {
        self.probe_type().id()
    }

    /// The underlying metric this probe gathers.
    pub(crate) fn probe_type(&self) -> ProbeType {
        match self {
            Self::Host(_) => ProbeType::Host,
            Self::OS(_) => ProbeType::OS,
            Self::Model(_) => ProbeType::Model,
            Self::Kernel(_) => ProbeType::Kernel,
            Self::Distro(_) => ProbeType::Distro,
            Self::Uptime(_) => ProbeType::Uptime,
            Self::Packages(_) => ProbeType::Packages,
            Self::Shell(_) => ProbeType::Shell,
            Self::Editor(_) => ProbeType::Editor,
            Self::Resolution(_) => ProbeType::Resolution,
            Self::DE(_) => ProbeType::DE,
            Self::WM(_) => ProbeType::WM,
            Self::WMTheme(_) => ProbeType::WMTheme,
            Self::Theme(_) => ProbeType::Theme,
            Self::Icons(_) => ProbeType::Icons,
            Self::Cursor(_) => ProbeType::Cursor,
            Self::Terminal(_) => ProbeType::Terminal,
            Self::TerminalFont(_) => ProbeType::TerminalFont,
            Self::CPU(_) => ProbeType::CPU,
            Self::GPU(_) => ProbeType::GPU,
            Self::Memory(_) => ProbeType::Memory,
            Self::Network(_) => ProbeType::Network,
            Self::Bluetooth(_) => ProbeType::Bluetooth,
            Self::BIOS(_) => ProbeType::BIOS,
            Self::GPUDriver(_) => ProbeType::GPUDriver,
            Self::CPUUsage(_) => ProbeType::CPUUsage,
            Self::Disk(_) => ProbeType::Disk,
            Self::Battery(_) => ProbeType::Battery,
            Self::PowerAdapter(_) => ProbeType::PowerAdapter,
            Self::Font(_) => ProbeType::Font,
            Self::Song(_) => ProbeType::Song,
            Self::LocalIP(_) => ProbeType::LocalIP,
            Self::PublicIP(_) => ProbeType::PublicIP,
            Self::Users(_) => ProbeType::Users,
            Self::Locale(_) => ProbeType::Locale,
            Self::Java(_) => ProbeType::Java,
            Self::Python(_) => ProbeType::Python,
            Self::Node(_) => ProbeType::Node,
            Self::Rust(_) => ProbeType::Rust,
        }
    }

    /// Build the `(label, probe function)` pair the renderer executes.
    pub fn get_funcs(&self) -> (String, ProbeResultFunction) {
        // Disk/GPU capture their options into the closure (mount filtering and
        // GPU-type filtering happen at gather time); the rest are option-
        // independent when gathering and format via `format_value`.
        let func: ProbeResultFunction = match self {
            Self::Disk(o) => crate::probe::disk_probe_fn(o.clone()),
            Self::GPU(o) => crate::probe::gpu_probe_fn(o.clone()),
            Self::Song(o) => crate::probe::song_probe_fn(o.clone()),
            _ => self.probe_type().into(),
        };
        (self.label().to_string(), func)
    }

    /// Render a probed value for this probe, honoring its options. Falls back
    /// to the option-free [`ProbeValue::format`] for probes without options.
    pub fn format_value(&self, value: &ProbeValue) -> String {
        match (self, value) {
            (Self::CPU(o), ProbeValue::CPU(model)) => crate::probe::format_cpu(model, o),
            (Self::OS(o), ProbeValue::OS(name)) => o.format(name),
            (Self::Kernel(o), ProbeValue::Kernel(v)) => o.format(v),
            (Self::Uptime(o), ProbeValue::Uptime(s)) => o.format(*s),
            (Self::Memory(o), ProbeValue::Memory(u, t)) => o.format(*u, *t),
            (Self::Shell(o), ProbeValue::Shell(name, ver)) => o.format(name, ver.as_deref()),
            (Self::DE(o), ProbeValue::DE(name, ver)) => o.format(name, ver.as_deref()),
            (Self::Packages(o), ProbeValue::Packages(counts)) => o.format(counts),
            (Self::Disk(o), ProbeValue::Disk(mount, name, used, total)) => {
                o.format(mount, name, *used, *total)
            }
            (Self::GPU(o), ProbeValue::GPU(name)) => o.format(name),
            _ => value.format(),
        }
    }
}
