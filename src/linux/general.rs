//! Identity, session, and CPU readouts.

use std::{fs, mem::MaybeUninit, path::Path};

use super::{
    accounts::passwd_field,
    cpu::{configured_cpus, cpuinfo_field},
    display::drm_resolutions,
    os_release::distribution_from,
    pci,
    process::{comm, terminal_name},
    read_trimmed,
    traits::{self, ReadoutError, ShellFormat, ShellKind},
    wm,
};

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

/// `value` with its first character upper-cased (`GNOME` stays, `sway`
/// becomes `Sway`).
fn ucfirst(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_on_this_host() {
        use crate::linux::traits::GeneralReadout as _;

        let general = GeneralReadout::new();
        assert!(!general.hostname().unwrap().is_empty());
        assert!(!general.username().unwrap().is_empty());
        assert!(general.cpu_cores().unwrap() >= 1);
        assert!(general.uptime().is_ok());
        assert!(general.cpu_usage().is_ok());
    }

    #[test]
    fn ucfirst_upper_cases_only_the_first_letter() {
        assert_eq!(ucfirst("sway"), "Sway");
        assert_eq!(ucfirst("GNOME"), "GNOME");
        assert_eq!(ucfirst("ubuntu:GNOME"), "Ubuntu:GNOME");
        assert_eq!(ucfirst(""), "");
    }
}
