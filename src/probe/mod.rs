//! Gathering system metrics.
//!
//! Each metric is a [`ProbeType`]. Converting one into a
//! [`ProbeResultFunction`] gives the function that gathers it, which renderers
//! run in parallel. The modules here each gather one kind of metric; the value
//! they return is a [`ProbeValue`], formatted later according to the config.

mod command;
mod cpu;
mod desktop;
mod disk;
mod display;
mod environment;
mod error;
mod gpu;
mod kind;
mod memory;
mod model;
mod network;
mod os;
mod packages;
mod readouts;
mod settings;
mod shell;
#[cfg(target_os = "linux")]
mod song;
mod terminal;
mod theme;
mod toolchains;
mod users;
mod value;

use tracing::debug_span;

use crate::config::{DiskOptions, GpuOptions, SongOptions};
use crate::readout::traits::{
    BatteryReadout as _, BatteryState, GeneralReadout as _, KernelReadout as _,
};

pub use cpu::format_cpu;
pub use disk::disk_probe_fn;
pub use error::ProbeError;
pub use gpu::gpu_probe_fn;
pub use kind::ProbeType;
pub use readouts::{
    battery_readout, general_readout, kernel_readout, memory_readout, network_readout,
    package_readout, product_readout,
};
#[cfg(target_os = "linux")]
pub use song::song_probe_fn;
pub use value::{ProbeList, ProbeResult, ProbeResultFunction, ProbeResultValue, ProbeValue};

/// MPRIS is Linux-only.
#[cfg(not(target_os = "linux"))]
pub fn song_probe_fn(_opts: SongOptions) -> ProbeResultFunction {
    Box::new(|| Err(ProbeError::Unimplemented))
}

/// A probe that gathers exactly one value.
fn single(gather: fn() -> Result<ProbeValue, ProbeError>) -> ProbeResultFunction {
    Box::new(move || gather().map(ProbeResultValue::Single))
}

impl From<ProbeType> for ProbeResultFunction {
    fn from(probe_type: ProbeType) -> Self {
        match probe_type {
            ProbeType::Host => single(|| {
                Ok(ProbeValue::Host(
                    general_readout().username()?,
                    general_readout().hostname()?,
                ))
            }),
            ProbeType::OS => single(|| Ok(ProbeValue::OS(os::name()?))),
            ProbeType::Distro => {
                single(|| Ok(ProbeValue::Distro(general_readout().distribution()?)))
            }
            // Every platform's model name already includes the vendor, if any.
            ProbeType::Model => single(|| Ok(ProbeValue::Model(String::new(), model::name()?))),
            ProbeType::Kernel => single(|| Ok(ProbeValue::Kernel(kernel_readout().os_release()?))),
            ProbeType::Uptime => single(|| Ok(ProbeValue::Uptime(general_readout().uptime()?))),
            ProbeType::Packages => single(|| {
                let _span = debug_span!("pkg_count").entered();
                Ok(ProbeValue::Packages(packages::counts()))
            }),
            ProbeType::Shell => single(|| {
                let (name, version) = shell::name_and_version()?;
                Ok(ProbeValue::Shell(name, version))
            }),
            ProbeType::Editor => single(|| Ok(ProbeValue::Editor(environment::editor()?))),
            ProbeType::Resolution => single(|| Ok(ProbeValue::Resolution(display::resolution()?))),
            ProbeType::DE => single(|| {
                let (name, version) = desktop::environment()?;
                Ok(ProbeValue::DE(name, version))
            }),
            ProbeType::WM => single(|| Ok(ProbeValue::WM(desktop::window_manager()?))),
            ProbeType::WMTheme => single(|| Ok(ProbeValue::WMTheme(theme::wm_theme()?))),
            ProbeType::Theme => single(|| Ok(ProbeValue::Theme(theme::gtk_theme()?))),
            ProbeType::Icons => single(|| Ok(ProbeValue::Icons(theme::icons()?))),
            ProbeType::Cursor => single(|| Err(ProbeError::Unimplemented)),
            ProbeType::Terminal => single(|| Ok(ProbeValue::Terminal(terminal::name()?))),
            ProbeType::TerminalFont => single(|| Ok(ProbeValue::TerminalFont(terminal::font()?))),
            ProbeType::CPU => single(|| Ok(ProbeValue::CPU(general_readout().cpu_model_name()?))),
            ProbeType::GPU => gpu_probe_fn(GpuOptions::default()),
            ProbeType::Memory => single(|| {
                let (used, total) = memory::used_and_total()?;
                Ok(ProbeValue::Memory(used, total))
            }),
            ProbeType::Network => single(|| Err(ProbeError::Unimplemented)),
            ProbeType::Bluetooth => single(|| Err(ProbeError::Unimplemented)),
            ProbeType::BIOS => single(|| Err(ProbeError::Unimplemented)),
            ProbeType::GPUDriver => single(|| Ok(ProbeValue::GPUDriver(gpu::driver()?))),
            ProbeType::CPUUsage => single(|| {
                let _span = debug_span!("cpu_usage_poll").entered();
                Ok(ProbeValue::CPUUsage(general_readout().cpu_usage()?))
            }),
            ProbeType::Disk => disk_probe_fn(DiskOptions::default()),
            ProbeType::Battery => {
                single(|| Ok(ProbeValue::Battery(battery_readout().percentage()?)))
            }
            // TODO: Check if it's correct and matches neofetch
            ProbeType::PowerAdapter => single(|| {
                let state = match battery_readout().status()? {
                    BatteryState::Charging => "Charging",
                    BatteryState::Discharging => "Discharging",
                };
                Ok(ProbeValue::PowerAdapter(state.to_string()))
            }),
            ProbeType::Font => single(|| Ok(ProbeValue::Font(theme::font()?))),
            ProbeType::Song => song_probe_fn(SongOptions::default()),
            ProbeType::LocalIP => single(|| Ok(ProbeValue::LocalIP(network::local_ip()?))),
            ProbeType::PublicIP => single(|| Err(ProbeError::Unimplemented)),
            ProbeType::Users => single(|| {
                let _span = debug_span!("user_scan").entered();
                Ok(ProbeValue::Users(users::login_users()))
            }),
            ProbeType::Locale => single(|| Ok(ProbeValue::Locale(environment::locale()?))),
            ProbeType::Java => single(|| Ok(ProbeValue::Java(toolchains::java()?))),
            ProbeType::Python => single(|| Ok(ProbeValue::Python(toolchains::python()?))),
            ProbeType::Node => single(|| Ok(ProbeValue::Node(toolchains::node()?))),
            ProbeType::Rust => single(|| Ok(ProbeValue::Rust(toolchains::rust()?))),
        }
    }
}
