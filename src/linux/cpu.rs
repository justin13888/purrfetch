//! CPU identity and counts, from `/proc/cpuinfo` and the kernel.

use super::traits::ReadoutError;

/// Logical CPUs the system is configured with (`_SC_NPROCESSORS_CONF`).
pub(super) fn configured_cpus() -> Result<usize, ReadoutError> {
    // SAFETY: `sysconf` only reads a configuration value.
    let n = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_CONF) };
    usize::try_from(n)
        .ok()
        .filter(|&n| n > 0)
        .ok_or(ReadoutError::MetricNotAvailable)
}

/// The value of the first `key : value` line of `/proc/cpuinfo` text whose
/// key matches case-insensitively.
pub(super) fn cpuinfo_field(cpuinfo: &str, key: &str) -> Option<String> {
    cpuinfo.lines().find_map(|line| {
        let (k, v) = line.split_once(':')?;
        k.trim()
            .eq_ignore_ascii_case(key)
            .then(|| v.trim().to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
