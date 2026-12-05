//! Native Linux system readouts.
//!
//! These replace libmacchina on Linux so the Linux binary carries only
//! MIT-compatible code and loads no system library at runtime: everything is
//! read from `/proc`, `/sys`, and the files package managers keep, through
//! libc system calls, or, where the platform offers nothing else, by running
//! a program with fixed arguments. Each readout keeps the behaviour of the
//! libmacchina 8.1 readout it replaces unless its documentation says
//! otherwise, and the module mirrors libmacchina's paths (`linux::X`,
//! `linux::traits::X`) so [`crate::readout`] can point at either.

mod packages;
mod pci;
mod sqlite;
pub mod traits;
mod wm;

use std::{
    ffi::CStr,
    fs,
    io::{BufRead, BufReader},
    mem::MaybeUninit,
    path::{Path, PathBuf},
};

pub use packages::PackageReadout;
use traits::{BatteryState, ReadoutError, ShellFormat, ShellKind};

/// Shells skipped when walking up from purr to the terminal it runs in.
const COMMON_SHELLS: [&str; 10] = [
    "sh", "su", "nu", "bash", "fish", "dash", "tcsh", "zsh", "ksh", "csh",
];

/// Bound on that walk, so a process tree made only of shells (or a `/proc`
/// that stops answering) cannot loop.
const MAX_TERMINAL_HOPS: usize = 64;

fn read_trimmed(path: impl AsRef<Path>) -> Result<String, ReadoutError> {
    let content = fs::read_to_string(path)?;
    Ok(content.strip_suffix('\n').unwrap_or(&content).to_string())
}

/// `sysinfo(2)`.
fn sysinfo() -> Result<libc::sysinfo, ReadoutError> {
    let mut info = MaybeUninit::<libc::sysinfo>::zeroed();
    // SAFETY: `info` is valid for writes of a `sysinfo` struct, and a zeroed
    // `sysinfo` (plain integers) is a valid value even if the call fails.
    if unsafe { libc::sysinfo(info.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    // SAFETY: zero-initialised above and filled by the kernel.
    Ok(unsafe { info.assume_init() })
}

/// Logical CPUs the system is configured with (`_SC_NPROCESSORS_CONF`).
fn configured_cpus() -> Result<usize, ReadoutError> {
    // SAFETY: `sysconf` only reads a configuration value.
    let n = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_CONF) };
    usize::try_from(n)
        .ok()
        .filter(|&n| n > 0)
        .ok_or(ReadoutError::MetricNotAvailable)
}

/// A string field of the effective user's passwd entry, looked up through
/// NSS (`getpwuid_r`), so LDAP and other directory users resolve too.
fn passwd_field(field: fn(&libc::passwd) -> *const libc::c_char) -> Result<String, ReadoutError> {
    // SAFETY: `geteuid` cannot fail and touches no memory.
    let uid = unsafe { libc::geteuid() };
    let mut buf = vec![0 as libc::c_char; 1024];
    loop {
        let mut entry = MaybeUninit::<libc::passwd>::zeroed();
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        // SAFETY: `entry`, `buf` (of the length passed), and `result` are
        // valid for writes for the duration of the call.
        let rc = unsafe {
            libc::getpwuid_r(
                uid,
                entry.as_mut_ptr(),
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
            )
        };
        if rc == libc::ERANGE && buf.len() < 1 << 20 {
            buf.resize(buf.len() * 2, 0);
            continue;
        }
        if rc != 0 || result.is_null() {
            return Err(ReadoutError::Other(
                "Unable to read account information.".to_string(),
            ));
        }
        // SAFETY: on success `entry` is initialised and its string pointers
        // point into `buf`, which outlives this borrow.
        let entry = unsafe { entry.assume_init() };
        let ptr = field(&entry);
        if ptr.is_null() {
            return Err(ReadoutError::MetricNotAvailable);
        }
        // SAFETY: a non-null passwd string is NUL-terminated inside `buf`.
        let value = unsafe { CStr::from_ptr(ptr) };
        return value
            .to_str()
            .map(str::to_string)
            .map_err(|_| ReadoutError::Other("Account information is not UTF-8.".to_string()));
    }
}

/// The value of `key` in `/proc/meminfo`-formatted `text`, in KiB.
fn meminfo_kib(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name == key).then(|| value.trim().trim_end_matches(" kB").parse().ok())?
    })
}

/// Memory in use, in KiB: total minus `MemAvailable`, or, on kernels too old
/// to report it, minus free, buffers, page cache, and reclaimable slab.
fn used_kib(meminfo: &str) -> Option<u64> {
    let total = meminfo_kib(meminfo, "MemTotal")?;
    match meminfo_kib(meminfo, "MemAvailable") {
        Some(available) if available > 0 => Some(total.saturating_sub(available)),
        _ => {
            let field = |key| meminfo_kib(meminfo, key).unwrap_or(0);
            Some(
                total
                    .saturating_sub(field("MemFree"))
                    .saturating_sub(field("Buffers"))
                    .saturating_sub(field("Cached"))
                    .saturating_sub(field("SReclaimable")),
            )
        }
    }
}

/// `NAME VERSION` from os-release text, else `NAME VERSION_ID`, else `NAME`.
fn distribution_from(os_release: &str) -> String {
    let (mut name, mut version, mut version_id) = ("", "", "");
    for line in os_release.lines() {
        let line = line.trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = unquote(value.trim());
        match key {
            "NAME" => name = value,
            "VERSION" => version = value,
            "VERSION_ID" => version_id = value,
            _ => {}
        }
    }
    match (version, version_id) {
        ("", "") => name.to_string(),
        ("", id) => format!("{name} {id}"),
        (v, _) => format!("{name} {v}"),
    }
}

/// `value` with its first character upper-cased (`GNOME` stays, `sway`
/// becomes `Sway`).
fn ucfirst(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn unquote(value: &str) -> &str {
    for quote in ['"', '\''] {
        if value.len() >= 2 && value.starts_with(quote) && value.ends_with(quote) {
            return &value[1..value.len() - 1];
        }
    }
    value
}

/// The `PPid` of `pid`, from `<proc_root>/<pid>/status`.
fn parent_pid(proc_root: &Path, pid: u32) -> Option<u32> {
    let status = fs::read_to_string(proc_root.join(pid.to_string()).join("status")).ok()?;
    status
        .lines()
        .find_map(|l| l.strip_prefix("PPid:"))
        .and_then(|v| v.trim().parse().ok())
}

fn comm(proc_root: &Path, pid: u32) -> Option<String> {
    let comm = fs::read_to_string(proc_root.join(pid.to_string()).join("comm")).ok()?;
    Some(comm.trim_end_matches('\n').to_string())
}

/// The terminal purr runs in: starting from the parent of `parent` (purr's
/// parent is normally the shell), the first ancestor whose name is not a
/// common shell. Stops at the last readable ancestor.
fn terminal_name(proc_root: &Path, parent: u32) -> Option<String> {
    let mut pid = parent_pid(proc_root, parent)?;
    let mut name = comm(proc_root, pid)?;
    for _ in 0..MAX_TERMINAL_HOPS {
        if !COMMON_SHELLS.contains(&name.as_str()) {
            break;
        }
        let Some(next) = parent_pid(proc_root, pid).filter(|&p| p != 0) else {
            break;
        };
        pid = next;
        match comm(proc_root, pid) {
            Some(next_name) => name = next_name,
            None => break,
        }
    }
    Some(name)
}

/// The first line of every DRM connector's `modes`: each connected
/// output's preferred mode.
fn drm_resolutions(drm: &Path) -> Option<String> {
    let mut connectors: Vec<PathBuf> = fs::read_dir(drm)
        .ok()?
        .map_while(Result::ok)
        .map(|e| e.path())
        .collect();
    connectors.sort();
    let modes: Vec<String> = connectors
        .iter()
        .filter_map(|c| {
            let file = fs::File::open(c.join("modes")).ok()?;
            BufReader::new(file).lines().next()?.ok()
        })
        .collect();
    Some(modes.join(", "))
}

/// The first battery (`BAT*`) under `power_supply`.
fn first_battery(power_supply: &Path) -> Result<PathBuf, ReadoutError> {
    let mut batteries: Vec<PathBuf> = fs::read_dir(power_supply)
        .map_err(|_| ReadoutError::Other("No batteries detected.".to_string()))?
        .map_while(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("BAT"))
        .map(|e| e.path())
        .collect();
    batteries.sort();
    batteries
        .into_iter()
        .next()
        .ok_or_else(|| ReadoutError::Other("No batteries detected.".to_string()))
}

fn battery_state(status: &str) -> Result<BatteryState, ReadoutError> {
    match status.trim().to_lowercase().as_str() {
        "charging" => Ok(BatteryState::Charging),
        "discharging" | "full" => Ok(BatteryState::Discharging),
        s => Err(ReadoutError::Other(format!(
            "Got an unexpected value \"{s}\" reading battery status"
        ))),
    }
}

/// The first non-loopback IPv4 address of `interface`, from `getifaddrs`.
fn interface_ipv4(interface: &str) -> Option<std::net::Ipv4Addr> {
    let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: `list` is valid for the write; on success it owns a linked
    // list released below with `freeifaddrs`.
    if unsafe { libc::getifaddrs(&mut list) } != 0 {
        return None;
    }
    let mut found = None;
    let mut cursor = list;
    while !cursor.is_null() {
        // SAFETY: `cursor` is a node of the list `getifaddrs` returned, which
        // stays valid until `freeifaddrs`.
        let entry = unsafe { &*cursor };
        cursor = entry.ifa_next;
        if entry.ifa_addr.is_null() || entry.ifa_name.is_null() {
            continue;
        }
        // SAFETY: both pointers are non-null and owned by the list.
        let (family, name) = unsafe {
            (
                i32::from((*entry.ifa_addr).sa_family),
                CStr::from_ptr(entry.ifa_name),
            )
        };
        if family != libc::AF_INET || name.to_bytes() != interface.as_bytes() {
            continue;
        }
        // SAFETY: an `AF_INET` address is a `sockaddr_in`.
        let addr = unsafe { *entry.ifa_addr.cast::<libc::sockaddr_in>() };
        let ip = std::net::Ipv4Addr::from(u32::from_be(addr.sin_addr.s_addr));
        if !ip.is_loopback() {
            found = Some(ip);
            break;
        }
    }
    // SAFETY: `list` came from a successful `getifaddrs` and is freed once.
    unsafe { libc::freeifaddrs(list) };
    found
}

pub struct GeneralReadout;

impl traits::GeneralReadout for GeneralReadout {
    fn new() -> Self {
        GeneralReadout
    }

    fn resolution(&self) -> Result<String, ReadoutError> {
        drm_resolutions(Path::new("/sys/class/drm")).ok_or_else(|| {
            ReadoutError::Other("Could not obtain screen resolution from /sys/class/drm".into())
        })
    }

    fn username(&self) -> Result<String, ReadoutError> {
        passwd_field(|p| p.pw_name)
    }

    fn hostname(&self) -> Result<String, ReadoutError> {
        read_trimmed("/proc/sys/kernel/hostname")
    }

    /// From `/etc/os-release`, or `/usr/lib/os-release` where the former is
    /// missing, as os-release(5) prescribes.
    fn distribution(&self) -> Result<String, ReadoutError> {
        let text = fs::read_to_string("/etc/os-release")
            .or_else(|_| fs::read_to_string("/usr/lib/os-release"))?;
        Ok(distribution_from(&text))
    }

    fn desktop_environment(&self) -> Result<String, ReadoutError> {
        let only_wm =
            || ReadoutError::Other("You appear to be only running a window manager.".into());
        let de = std::env::var("XDG_CURRENT_DESKTOP")
            .or_else(|_| std::env::var("DESKTOP_SESSION"))
            .map_err(|_| only_wm())?;
        if de.eq_ignore_ascii_case("xinitrc") {
            return Err(only_wm());
        }
        Ok(ucfirst(&de))
    }

    fn window_manager(&self) -> Result<String, ReadoutError> {
        wm::window_manager()
    }

    fn terminal(&self) -> Result<String, ReadoutError> {
        terminal_name(Path::new("/proc"), std::os::unix::process::parent_id())
            .filter(|name| !name.is_empty())
            .ok_or_else(|| ReadoutError::Other("Querying terminal information failed".into()))
    }

    /// The current shell is purr's parent process, named as `/proc` reports
    /// it whatever `format` asks; the default shell is the passwd entry's.
    fn shell(&self, format: ShellFormat, kind: ShellKind) -> Result<String, ReadoutError> {
        match kind {
            ShellKind::Current => comm(Path::new("/proc"), std::os::unix::process::parent_id())
                .ok_or_else(|| ReadoutError::Other("Unable to read current shell.".into())),
            ShellKind::Default => {
                let path = passwd_field(|p| p.pw_shell)?;
                Ok(match format {
                    ShellFormat::Absolute => path,
                    ShellFormat::Relative => Path::new(&path)
                        .file_name()
                        .map_or(path.clone(), |n| n.to_string_lossy().into_owned()),
                })
            }
        }
    }

    /// The first `model name` in `/proc/cpuinfo`; empty where the kernel
    /// reports none (as on many ARM systems), as libmacchina's is.
    fn cpu_model_name(&self) -> Result<String, ReadoutError> {
        let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        Ok(cpuinfo_field(&cpuinfo, "model name").unwrap_or_default())
    }

    fn cpu_usage(&self) -> Result<usize, ReadoutError> {
        let info = sysinfo()?;
        let load = info.loads[0] as f64 / f64::from(1u32 << libc::SI_LOAD_SHIFT);
        Ok((load / configured_cpus()? as f64 * 100.0).round() as usize)
    }

    fn cpu_physical_cores(&self) -> Result<usize, ReadoutError> {
        let cpuinfo = fs::read_to_string("/proc/cpuinfo")?;
        cpuinfo_field(&cpuinfo, "cpu cores")
            .and_then(|v| v.parse().ok())
            .ok_or(ReadoutError::MetricNotAvailable)
    }

    fn cpu_cores(&self) -> Result<usize, ReadoutError> {
        configured_cpus()
    }

    fn uptime(&self) -> Result<usize, ReadoutError> {
        usize::try_from(sysinfo()?.uptime).map_err(|_| ReadoutError::MetricNotAvailable)
    }

    fn os_name(&self) -> Result<String, ReadoutError> {
        Err(ReadoutError::NotImplemented)
    }

    fn gpus(&self) -> Result<Vec<String>, ReadoutError> {
        pci::system_gpu_names().ok_or(ReadoutError::MetricNotAvailable)
    }
}

/// The value of the first `key : value` line of `/proc/cpuinfo` text whose
/// key matches case-insensitively.
fn cpuinfo_field(cpuinfo: &str, key: &str) -> Option<String> {
    cpuinfo.lines().find_map(|line| {
        let (k, v) = line.split_once(':')?;
        k.trim()
            .eq_ignore_ascii_case(key)
            .then(|| v.trim().to_string())
    })
}

pub struct KernelReadout;

impl traits::KernelReadout for KernelReadout {
    fn new() -> Self {
        KernelReadout
    }

    fn os_release(&self) -> Result<String, ReadoutError> {
        read_trimmed("/proc/sys/kernel/osrelease")
    }
}

pub struct MemoryReadout;

impl traits::MemoryReadout for MemoryReadout {
    fn new() -> Self {
        MemoryReadout
    }

    fn total(&self) -> Result<u64, ReadoutError> {
        meminfo_kib(&fs::read_to_string("/proc/meminfo")?, "MemTotal")
            .ok_or(ReadoutError::MetricNotAvailable)
    }

    fn used(&self) -> Result<u64, ReadoutError> {
        used_kib(&fs::read_to_string("/proc/meminfo")?).ok_or(ReadoutError::MetricNotAvailable)
    }
}

pub struct BatteryReadout;

impl traits::BatteryReadout for BatteryReadout {
    fn new() -> Self {
        BatteryReadout
    }

    fn percentage(&self) -> Result<u8, ReadoutError> {
        let battery = first_battery(Path::new("/sys/class/power_supply"))?;
        let text = read_trimmed(battery.join("capacity"))?;
        text.trim().parse().map_err(|e| {
            ReadoutError::Other(format!(
                "Could not parse the value '{text}' into a digit: {e:?}"
            ))
        })
    }

    fn status(&self) -> Result<BatteryState, ReadoutError> {
        let battery = first_battery(Path::new("/sys/class/power_supply"))?;
        battery_state(&fs::read_to_string(battery.join("status"))?)
    }
}

pub struct NetworkReadout;

impl traits::NetworkReadout for NetworkReadout {
    fn new() -> Self {
        NetworkReadout
    }

    fn logical_address(&self, interface: Option<&str>) -> Result<String, ReadoutError> {
        interface
            .and_then(interface_ipv4)
            .map(|ip| ip.to_string())
            .ok_or_else(|| ReadoutError::Other("Unable to get local IPv4 address.".into()))
    }
}

pub struct ProductReadout;

impl traits::ProductReadout for ProductReadout {
    fn new() -> Self {
        ProductReadout
    }

    fn vendor(&self) -> Result<String, ReadoutError> {
        read_trimmed("/sys/class/dmi/id/sys_vendor")
    }

    fn family(&self) -> Result<String, ReadoutError> {
        read_trimmed("/sys/class/dmi/id/product_family")
    }

    fn product(&self) -> Result<String, ReadoutError> {
        read_trimmed("/sys/class/dmi/id/product_name")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linux::traits::{
        GeneralReadout as _, KernelReadout as _, MemoryReadout as _, NetworkReadout as _,
    };

    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("purrfetch-linux-test-{}-{id}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn process(&self, pid: u32, ppid: u32, comm: &str) {
            let dir = self.0.join(pid.to_string());
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("comm"), format!("{comm}\n")).unwrap();
            fs::write(
                dir.join("status"),
                format!("Name:\t{comm}\nPPid:\t{ppid}\n"),
            )
            .unwrap();
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn terminal_skips_shells_above_the_parent() {
        let proc = TempDir::new();
        proc.process(1, 0, "systemd");
        proc.process(10, 1, "kitty");
        proc.process(11, 10, "zsh");
        proc.process(12, 11, "bash");
        proc.process(13, 12, "mise");
        assert_eq!(terminal_name(&proc.0, 13).as_deref(), Some("kitty"));
        // purr's parent's parent is already the terminal.
        assert_eq!(terminal_name(&proc.0, 11).as_deref(), Some("kitty"));
    }

    #[test]
    fn terminal_stops_at_the_last_readable_ancestor() {
        let proc = TempDir::new();
        proc.process(20, 99, "bash");
        proc.process(21, 20, "zsh");
        assert_eq!(terminal_name(&proc.0, 21).as_deref(), Some("bash"));
        assert_eq!(terminal_name(&proc.0, 404), None);
    }

    #[test]
    fn terminal_walk_is_bounded() {
        let proc = TempDir::new();
        proc.process(30, 30, "sh");
        assert_eq!(terminal_name(&proc.0, 30).as_deref(), Some("sh"));
    }

    #[test]
    fn distribution_prefers_version_then_version_id() {
        assert_eq!(
            distribution_from(
                "NAME=\"Fedora Linux\"\nVERSION=\"44 (Workstation Edition)\"\nVERSION_ID=44\n"
            ),
            "Fedora Linux 44 (Workstation Edition)"
        );
        assert_eq!(
            distribution_from("PRETTY_NAME='Arch Linux'\nNAME='Arch Linux'\nVERSION_ID=rolling\n"),
            "Arch Linux rolling"
        );
        assert_eq!(distribution_from("NAME=Gentoo\n# VERSION=x\n"), "Gentoo");
    }

    #[test]
    fn memory_uses_available_then_the_old_formula() {
        let modern =
            "MemTotal:       32000000 kB\nMemFree:  1000 kB\nMemAvailable:   20000000 kB\n";
        assert_eq!(meminfo_kib(modern, "MemTotal"), Some(32_000_000));
        assert_eq!(used_kib(modern), Some(12_000_000));
        let old = "MemTotal: 1000 kB\nMemFree: 100 kB\nBuffers: 50 kB\nCached: 200 kB\n\
                   SwapCached: 7 kB\nSReclaimable: 50 kB\n";
        assert_eq!(used_kib(old), Some(600));
        assert_eq!(used_kib("MemFree: 1 kB\n"), None);
    }

    #[test]
    fn battery_state_maps_full_to_discharging() {
        assert_eq!(battery_state("Charging\n").unwrap(), BatteryState::Charging);
        assert_eq!(
            battery_state("Discharging\n").unwrap(),
            BatteryState::Discharging
        );
        assert_eq!(battery_state("Full\n").unwrap(), BatteryState::Discharging);
        assert!(battery_state("Not charging\n").is_err());
    }

    #[test]
    fn first_battery_skips_adapters() {
        let dir = TempDir::new();
        for name in ["AC", "BAT1", "BAT0", "hidpp_battery_0"] {
            fs::create_dir_all(dir.0.join(name)).unwrap();
        }
        assert_eq!(first_battery(&dir.0).unwrap(), dir.0.join("BAT0"));
        assert!(first_battery(&dir.0.join("missing")).is_err());
    }

    #[test]
    fn resolution_joins_each_connectors_first_mode() {
        let drm = TempDir::new();
        for (connector, modes) in [
            ("card1-DP-1", "2560x1440\n1920x1080\n"),
            ("card1-HDMI-A-1", ""),
            ("card1-eDP-1", "1920x1200\n"),
        ] {
            fs::create_dir_all(drm.0.join(connector)).unwrap();
            fs::write(drm.0.join(connector).join("modes"), modes).unwrap();
        }
        fs::create_dir_all(drm.0.join("card1")).unwrap();
        assert_eq!(
            drm_resolutions(&drm.0).as_deref(),
            Some("2560x1440, 1920x1200")
        );
        assert_eq!(drm_resolutions(&drm.0.join("missing")), None);
    }

    #[test]
    fn cpuinfo_fields_take_the_first_match() {
        let cpuinfo = "processor\t: 0\nmodel name\t: AMD Ryzen 7 7800X3D 8-Core Processor\n\
                       cpu cores\t: 8\nprocessor\t: 1\nmodel name\t: other\n";
        assert_eq!(
            cpuinfo_field(cpuinfo, "model name").as_deref(),
            Some("AMD Ryzen 7 7800X3D 8-Core Processor")
        );
        assert_eq!(cpuinfo_field(cpuinfo, "cpu cores").as_deref(), Some("8"));
        assert_eq!(cpuinfo_field(cpuinfo, "Hardware"), None);
    }

    #[test]
    fn live_readouts_answer_on_this_host() {
        let general = GeneralReadout::new();
        assert!(!general.hostname().unwrap().is_empty());
        assert!(!general.username().unwrap().is_empty());
        assert!(general.cpu_cores().unwrap() >= 1);
        assert!(general.uptime().is_ok());
        assert!(general.cpu_usage().is_ok());
        assert!(!KernelReadout::new().os_release().unwrap().is_empty());
        let memory = MemoryReadout::new();
        assert!(memory.used().unwrap() <= memory.total().unwrap());
        assert!(NetworkReadout::new().logical_address(None).is_err());
        assert!(NetworkReadout::new().logical_address(Some("lo")).is_err());
    }

    #[test]
    fn ucfirst_upper_cases_only_the_first_letter() {
        assert_eq!(ucfirst("sway"), "Sway");
        assert_eq!(ucfirst("GNOME"), "GNOME");
        assert_eq!(ucfirst("ubuntu:GNOME"), "Ubuntu:GNOME");
        assert_eq!(ucfirst(""), "");
    }
}
