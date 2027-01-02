//! Mounted file systems and their space.

use std::{
    ffi::CString,
    fs,
    mem::MaybeUninit,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

/// A mounted file system. Sizes are in bytes, 0 when they can't be read.
#[derive(Debug, PartialEq, Eq)]
pub struct Mount {
    pub device: String,
    pub path: PathBuf,
    pub used: u64,
    pub total: u64,
}

/// Mounted file systems that hold files, in mount order.
pub fn mounts() -> Vec<Mount> {
    let table = fs::read("/proc/mounts").unwrap_or_default();
    storage_mounts(&String::from_utf8_lossy(&table))
        .into_iter()
        .map(|(device, path)| {
            let (used, total) = disk_space(&path).unwrap_or_default();
            Mount {
                device,
                path,
                used,
                total,
            }
        })
        .collect()
}

/// Devices and mount points in `/proc/mounts`-formatted `table`, without
/// pseudo file systems. Network and automounted file systems are left out too:
/// querying one whose server is gone can block forever.
fn storage_mounts(table: &str) -> Vec<(String, PathBuf)> {
    const SKIPPED: [&str; 18] = [
        "autofs",
        "cgroup",
        "cgroup2",
        "cifs",
        "devpts",
        "devtmpfs",
        "hugetlbfs",
        "iso9660",
        "mqueue",
        "nfs",
        "nfs4",
        "proc",
        "pstore",
        "rootfs",
        "rpc_pipefs",
        "squashfs",
        "sysfs",
        "tmpfs",
    ];
    let mut seen = Vec::new();
    for line in table.lines() {
        let mut fields = line.split_whitespace();
        let (Some(device), Some(path), Some(kind)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if SKIPPED.contains(&kind)
            || device.starts_with("sunrpc")
            || path.starts_with("/sys")
            || path.starts_with("/proc")
            || (path.starts_with("/run") && !path.starts_with("/run/media"))
            || seen.contains(&(device, path, kind))
        {
            continue;
        }
        seen.push((device, path, kind));
    }
    seen.into_iter()
        .map(|(device, path, _)| {
            let path = path
                .replace("\\040", " ")
                .replace("\\011", "\t")
                .replace("\\012", "\n")
                .replace("\\134", "\\");
            (device.to_string(), path.into())
        })
        .collect()
}

/// Used and total bytes of the file system at `path`, counting space reserved
/// for root as used.
fn disk_space(path: &Path) -> Option<(u64, u64)> {
    let path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stat = MaybeUninit::<libc::statvfs>::zeroed();
    // SAFETY: `path` is NUL-terminated and `stat` is valid for writes.
    if unsafe { libc::statvfs(path.as_ptr(), stat.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: zero-initialised above and filled by the kernel.
    let stat = unsafe { stat.assume_init() };
    let total = stat.f_bsize.saturating_mul(stat.f_blocks);
    let available = stat.f_bsize.saturating_mul(stat.f_bavail);
    Some((total.saturating_sub(available), total))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Free space moves while tests run, so only sizes are compared.
    #[test]
    fn mounts_match_sysinfo() {
        let expected: Vec<_> = sysinfo::Disks::new_with_refreshed_list()
            .iter()
            .map(|d| {
                let device = d.name().to_string_lossy().into_owned();
                (device, d.mount_point().to_path_buf(), d.total_space())
            })
            .collect();
        let found: Vec<_> = mounts()
            .into_iter()
            .map(|m| (m.device, m.path, m.total))
            .collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn storage_mounts_filters_and_unescapes() {
        let table = "\
/dev/sda1 / ext4 rw 0 0
/dev/sda1 / ext4 rw 0 0
proc /proc proc rw 0 0
tmpfs /tmp tmpfs rw 0 0
server:/home /home nfs4 rw,hard 0 0
//server/share /srv cifs rw 0 0
systemd-1 /efi autofs rw 0 0
/dev/sdb1 /run/lock ext4 rw 0 0
/dev/sdc1 /run/media/me/My\\040Disk vfat rw 0 0
/dev/sdd1 /mnt/a\\134040b ext4 rw 0 0
malformed
";
        let found: Vec<_> = storage_mounts(table)
            .into_iter()
            .map(|(device, path)| (device, path.to_string_lossy().into_owned()))
            .collect();
        let expected = [
            ("/dev/sda1", "/"),
            ("/dev/sdc1", "/run/media/me/My Disk"),
            ("/dev/sdd1", "/mnt/a\\040b"),
        ];
        assert_eq!(
            found,
            expected.map(|(device, path)| (device.to_string(), path.to_string()))
        );
    }
}
