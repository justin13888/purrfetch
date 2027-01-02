//! Mounted disks and their usage.

use std::path::PathBuf;

use tracing::debug_span;

use super::{ProbeResultFunction, ProbeResultValue, ProbeValue};
use crate::config::DiskOptions;

/// Build the disk probe, filtering mount points by `opts.show` (empty = all).
pub fn disk_probe_fn(opts: DiskOptions) -> ProbeResultFunction {
    Box::new(move || {
        let _span = debug_span!("disk_scan").entered();
        let entries: Vec<ProbeValue> = disks()
            .into_iter()
            .filter(|(mount, ..)| {
                opts.show.is_empty() || opts.show.iter().any(|s| mount == std::path::Path::new(s))
            })
            .map(|(mount, name, used, total)| ProbeValue::Disk(mount, name, used, total))
            .collect();
        Ok(ProbeResultValue::Multiple(entries))
    })
}

/// Every disk as `(mount point, device name, used bytes, total bytes)`.
#[cfg(target_os = "linux")]
fn disks() -> Vec<(PathBuf, String, u64, u64)> {
    crate::linux::mounts()
        .into_iter()
        .map(|m| (m.path, m.device, m.used, m.total))
        .collect()
}

#[cfg(not(target_os = "linux"))]
fn disks() -> Vec<(PathBuf, String, u64, u64)> {
    sysinfo::Disks::new_with_refreshed_list()
        .iter()
        .map(|disk| {
            (
                disk.mount_point().to_path_buf(),
                disk.name().to_string_lossy().to_string(),
                disk.total_space().saturating_sub(disk.available_space()),
                disk.total_space(),
            )
        })
        .collect()
}
