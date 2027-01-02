//! Curated example presets for `--example`: canned probe values rendered
//! through the real formatting pipeline, so any distro's output can be shown
//! on any machine (README gallery, docs, screenshots) with fully fictional
//! identities and deterministic values.
//!
//! This module must never touch live readouts: no libmacchina, no env vars,
//! no clocks. Every preset field is a compile-time constant, which is what
//! keeps the generated gallery SVGs byte-stable across runs and hosts.

mod presets;

use std::path::PathBuf;

use crate::config::{CoresMode, ProbeConfig};
use crate::probe::{
    ProbeError, ProbeResult, ProbeResultFunction, ProbeResultValue, ProbeType, ProbeValue,
};
pub use presets::{
    ARCH, DEBIAN_SERVER, FEDORA_DESKTOP, GENTOO, MACOS, NIXOS, UBUNTU, VOID, WINDOWS,
};

/// The presets selectable via `purr --example <PRESET>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum DemoPresetId {
    /// Fedora Workstation desktop (the README hero).
    FedoraDesktop,
    Arch,
    Nixos,
    Gentoo,
    DebianServer,
    Ubuntu,
    Macos,
    Windows,
    Void,
}

impl DemoPresetId {
    pub const ALL: [DemoPresetId; 9] = [
        Self::FedoraDesktop,
        Self::Arch,
        Self::Nixos,
        Self::Gentoo,
        Self::DebianServer,
        Self::Ubuntu,
        Self::Macos,
        Self::Windows,
        Self::Void,
    ];

    pub fn preset(self) -> &'static DemoPreset {
        match self {
            Self::FedoraDesktop => &FEDORA_DESKTOP,
            Self::Arch => &ARCH,
            Self::Nixos => &NIXOS,
            Self::Gentoo => &GENTOO,
            Self::DebianServer => &DEBIAN_SERVER,
            Self::Ubuntu => &UBUNTU,
            Self::Macos => &MACOS,
            Self::Windows => &WINDOWS,
            Self::Void => &VOID,
        }
    }
}

/// One curated fake system. `None`/empty fields render as a live probe
/// failure would (the line is skipped), e.g. no DE on the server preset.
///
/// Strings are stored post-cleanup (what neofetch would display): the CPU
/// string carries its core count and clock baked in, the OS string its
/// architecture, and the DE version its `(Wayland)` suffix — see
/// [`normalize_probes`] for why.
pub struct DemoPreset {
    pub username: &'static str,
    /// Dot-free by convention, so `title_fqdn` on/off renders identically.
    pub hostname: &'static str,
    /// Pretty distro name; drives logo lookup, tint, and JSON `distro`.
    pub distro: &'static str,
    pub os: &'static str,
    pub model: Option<(&'static str, &'static str)>,
    pub kernel: &'static str,
    pub uptime_secs: usize,
    pub packages: &'static [(&'static str, usize)],
    pub shell: Option<(&'static str, Option<&'static str>)>,
    pub resolution: Option<&'static str>,
    pub de: Option<(&'static str, Option<&'static str>)>,
    pub wm: Option<&'static str>,
    pub wm_theme: Option<&'static str>,
    pub theme: Option<&'static str>,
    pub icons: Option<&'static str>,
    pub cursor: Option<&'static str>,
    pub terminal: Option<&'static str>,
    pub terminal_font: Option<&'static str>,
    pub cpu: &'static str,
    pub gpus: &'static [&'static str],
    /// (used, total) in KiB, like the live memory probe.
    pub memory_kib: (u64, u64),
    /// (mount, filesystem, used, total) in bytes.
    pub disk: Option<(&'static str, &'static str, u64, u64)>,
    pub battery: Option<u8>,
    pub song: Option<&'static str>,
    pub local_ip: Option<&'static str>,
    pub locale: Option<&'static str>,
}

impl DemoPreset {
    /// Canned result for one metric. Total over [`ProbeType`]: every arm
    /// returns `Ok` or `Err(MetricsUnavailable)` (mirroring a live probe
    /// failing, which the renderers skip), never panics.
    pub fn value(&self, t: ProbeType) -> ProbeResult {
        fn one(v: ProbeValue) -> ProbeResult {
            Ok(ProbeResultValue::Single(v))
        }
        fn opt<T>(v: Option<T>, f: impl FnOnce(T) -> ProbeValue) -> ProbeResult {
            v.map(f)
                .map(ProbeResultValue::Single)
                .ok_or(ProbeError::MetricsUnavailable)
        }
        match t {
            ProbeType::Host => one(ProbeValue::Host(self.username.into(), self.hostname.into())),
            ProbeType::OS => one(ProbeValue::OS(self.os.into())),
            ProbeType::Distro => one(ProbeValue::Distro(self.distro.into())),
            ProbeType::Model => opt(self.model, |(v, p)| ProbeValue::Model(v.into(), p.into())),
            ProbeType::Kernel => one(ProbeValue::Kernel(self.kernel.into())),
            ProbeType::Uptime => one(ProbeValue::Uptime(self.uptime_secs)),
            ProbeType::Packages => one(ProbeValue::Packages(
                self.packages
                    .iter()
                    .map(|&(m, c)| (m.to_string(), c))
                    .collect(),
            )),
            ProbeType::Shell => opt(self.shell, |(n, v)| {
                ProbeValue::Shell(n.into(), v.map(Into::into))
            }),
            ProbeType::Resolution => opt(self.resolution, |r| ProbeValue::Resolution(r.into())),
            ProbeType::DE => opt(self.de, |(n, v)| {
                ProbeValue::DE(n.into(), v.map(Into::into))
            }),
            ProbeType::WM => opt(self.wm, |w| ProbeValue::WM(w.into())),
            ProbeType::WMTheme => opt(self.wm_theme, |w| ProbeValue::WMTheme(w.into())),
            ProbeType::Theme => opt(self.theme, |v| ProbeValue::Theme(v.into())),
            ProbeType::Icons => opt(self.icons, |v| ProbeValue::Icons(v.into())),
            ProbeType::Cursor => opt(self.cursor, |v| ProbeValue::Cursor(v.into())),
            ProbeType::Terminal => opt(self.terminal, |v| ProbeValue::Terminal(v.into())),
            ProbeType::TerminalFont => {
                opt(self.terminal_font, |v| ProbeValue::TerminalFont(v.into()))
            }
            ProbeType::CPU => one(ProbeValue::CPU(self.cpu.into())),
            ProbeType::GPU => Ok(ProbeResultValue::Multiple(
                self.gpus
                    .iter()
                    .map(|&g| ProbeValue::GPU(g.into()))
                    .collect(),
            )),
            ProbeType::Memory => one(ProbeValue::Memory(self.memory_kib.0, self.memory_kib.1)),
            ProbeType::Disk => opt(self.disk, |(m, n, used, total)| {
                ProbeValue::Disk(PathBuf::from(m), n.into(), used, total)
            }),
            ProbeType::Battery => opt(self.battery, ProbeValue::Battery),
            ProbeType::Song => opt(self.song, |s| ProbeValue::Song(s.into())),
            ProbeType::LocalIP => opt(self.local_ip, |v| ProbeValue::LocalIP(v.into())),
            ProbeType::Users => one(ProbeValue::Users(vec![self.username.to_string()])),
            ProbeType::Locale => opt(self.locale, |v| ProbeValue::Locale(v.into())),
            // Not part of the curated data — render as a live probe failure.
            ProbeType::Editor
            | ProbeType::Network
            | ProbeType::Bluetooth
            | ProbeType::BIOS
            | ProbeType::GPUDriver
            | ProbeType::CPUUsage
            | ProbeType::PowerAdapter
            | ProbeType::Font
            | ProbeType::PublicIP
            | ProbeType::Java
            | ProbeType::Python
            | ProbeType::Node
            | ProbeType::Rust => Err(ProbeError::MetricsUnavailable),
        }
    }

    /// Canned probe closure — same shape as a live probe, never blocks.
    pub fn probe_fn(&'static self, t: ProbeType) -> ProbeResultFunction {
        Box::new(move || self.value(t))
    }
}

/// Neutralize the format-time options that would leak live data into demo
/// output: `format_cpu` reads live core counts/clocks (baked into the preset
/// CPU string instead), `DistroOptions` appends the compile-time arch (baked
/// into the preset OS string), and `shell_path` reads `$SHELL`.
pub fn normalize_probes(probes: &mut [ProbeConfig]) {
    for p in probes {
        match p {
            ProbeConfig::OS(o) => o.os_arch = false,
            ProbeConfig::CPU(o) => {
                o.cores = CoresMode::Off;
                o.speed = false;
            }
            ProbeConfig::Shell(o) => o.path = false,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `ProbeType`, kept in sync with the enum by the compiler wherever
    /// possible (the `value()` match is exhaustive; this list feeds tests).
    const ALL_PROBE_TYPES: [ProbeType; 39] = [
        ProbeType::Host,
        ProbeType::OS,
        ProbeType::Model,
        ProbeType::Kernel,
        ProbeType::Distro,
        ProbeType::Uptime,
        ProbeType::Packages,
        ProbeType::Shell,
        ProbeType::Editor,
        ProbeType::Resolution,
        ProbeType::DE,
        ProbeType::WM,
        ProbeType::WMTheme,
        ProbeType::Theme,
        ProbeType::Icons,
        ProbeType::Cursor,
        ProbeType::Terminal,
        ProbeType::TerminalFont,
        ProbeType::CPU,
        ProbeType::GPU,
        ProbeType::Memory,
        ProbeType::Network,
        ProbeType::Bluetooth,
        ProbeType::BIOS,
        ProbeType::GPUDriver,
        ProbeType::CPUUsage,
        ProbeType::Disk,
        ProbeType::Battery,
        ProbeType::PowerAdapter,
        ProbeType::Font,
        ProbeType::Song,
        ProbeType::LocalIP,
        ProbeType::PublicIP,
        ProbeType::Users,
        ProbeType::Locale,
        ProbeType::Java,
        ProbeType::Python,
        ProbeType::Node,
        ProbeType::Rust,
    ];

    /// Format `preset`'s values through a normalized neofetch-default config.
    fn render_default(preset: &DemoPreset) -> Vec<String> {
        let mut probes = ProbeConfig::default_neofetch();
        normalize_probes(&mut probes);
        probes
            .iter()
            .filter_map(|p| match preset.value(p.probe_type()) {
                Ok(ProbeResultValue::Single(v)) => Some(p.format_value(&v)),
                Ok(ProbeResultValue::Multiple(vs)) => Some(
                    vs.iter()
                        .map(|v| p.format_value(v))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                Err(_) => None,
            })
            .collect()
    }

    #[test]
    fn every_preset_is_total_over_probe_types() {
        for id in DemoPresetId::ALL {
            let preset = id.preset();
            for t in ALL_PROBE_TYPES {
                match preset.value(t) {
                    Ok(_) | Err(ProbeError::MetricsUnavailable) => {}
                    Err(e) => panic!("{id:?}/{t:?}: unexpected error {e}"),
                }
            }
        }
    }

    #[test]
    fn every_preset_covers_the_core_probes() {
        const CORE: [ProbeType; 9] = [
            ProbeType::Host,
            ProbeType::OS,
            ProbeType::Kernel,
            ProbeType::Uptime,
            ProbeType::Packages,
            ProbeType::Shell,
            ProbeType::CPU,
            ProbeType::GPU,
            ProbeType::Memory,
        ];
        for id in DemoPresetId::ALL {
            let preset = id.preset();
            for t in CORE {
                assert!(
                    preset.value(t).is_ok(),
                    "{id:?} is missing core probe {t:?}"
                );
            }
        }
    }

    #[test]
    fn hero_preset_covers_the_full_neofetch_default() {
        for p in ProbeConfig::default_neofetch() {
            assert!(
                FEDORA_DESKTOP.value(p.probe_type()).is_ok(),
                "hero preset is missing {} (would leave a hole in the README render)",
                p.label()
            );
        }
    }

    #[test]
    fn demo_formatting_is_deterministic_and_env_free() {
        for id in DemoPresetId::ALL {
            let preset = id.preset();
            assert_eq!(render_default(preset), render_default(preset), "{id:?}");

            // The normalized CPU line must be exactly the baked string: no
            // live core count or clock appended at format time.
            let mut cpu = ProbeConfig::default_neofetch()
                .into_iter()
                .find(|p| matches!(p, ProbeConfig::CPU(_)))
                .unwrap();
            normalize_probes(std::slice::from_mut(&mut cpu));
            let Ok(ProbeResultValue::Single(v)) = preset.value(ProbeType::CPU) else {
                panic!("{id:?}: CPU must be a single value");
            };
            assert_eq!(cpu.format_value(&v), preset.cpu, "{id:?}");
        }
    }
}
