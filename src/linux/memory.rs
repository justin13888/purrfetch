//! Memory use, from `/proc/meminfo`.

use std::fs;

use super::traits::{self, ReadoutError};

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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn used_is_within_total_on_this_host() {
        use crate::linux::traits::MemoryReadout as _;

        let memory = MemoryReadout::new();
        assert!(memory.used().unwrap() <= memory.total().unwrap());
    }
}
