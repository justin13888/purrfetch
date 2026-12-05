//! GPU names from sysfs PCI devices and the system's `pci.ids` database, the
//! fallback for when udev has not already named them.

use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
};

const PCI_IDS: [&str; 2] = ["/usr/share/hwdata/pci.ids", "/usr/share/misc/pci.ids"];

/// Names of the display controllers (PCI class `0x03xxxx`) under
/// `devices`, looked up in the first readable `pci.ids` of `databases`.
/// `None` when no database is readable or no controller has a name.
pub(super) fn gpu_names(devices: &Path, databases: &[&Path]) -> Option<Vec<String>> {
    let ids: Vec<DeviceIds> = fs::read_dir(devices)
        .ok()?
        .map_while(Result::ok)
        .filter_map(|entry| DeviceIds::read(&entry.path()))
        .filter(|ids| ids.class.starts_with("03"))
        .collect();
    if ids.is_empty() {
        return None;
    }
    let database = databases
        .iter()
        .find_map(|path| fs::File::open(path).ok())?;
    let lines: Vec<String> = BufReader::new(database)
        .lines()
        .map_while(Result::ok)
        .collect();
    let names: Vec<String> = ids.iter().filter_map(|ids| lookup(&lines, ids)).collect();
    (!names.is_empty()).then_some(names)
}

pub(super) fn system_gpu_names() -> Option<Vec<String>> {
    gpu_names(Path::new("/sys/bus/pci/devices"), &PCI_IDS.map(Path::new))
}

/// A PCI device's ids as sysfs reports them, lowercase hex without `0x`.
#[derive(Debug, Default)]
struct DeviceIds {
    class: String,
    vendor: String,
    device: String,
    subvendor: String,
    subdevice: String,
}

impl DeviceIds {
    fn read(dir: &Path) -> Option<Self> {
        let read = |name: &str| -> Option<String> {
            let raw = fs::read_to_string(dir.join(name)).ok()?;
            let raw = raw.trim();
            Some(raw.strip_prefix("0x").unwrap_or(raw).to_ascii_lowercase())
        };
        Some(Self {
            class: read("class")?,
            vendor: read("vendor")?,
            device: read("device")?,
            subvendor: read("subsystem_vendor").unwrap_or_default(),
            subdevice: read("subsystem_device").unwrap_or_default(),
        })
    }
}

/// The device's name in `pci.ids`: the bracketed part of its subsystem's
/// name when that has one (`Navi 31 [Sapphire Pulse Radeon RX 7900 XTX]`
/// -> `Sapphire Pulse Radeon RX 7900 XTX`), else the device's own name.
fn lookup(lines: &[String], ids: &DeviceIds) -> Option<String> {
    let vendor_at = lines
        .iter()
        .position(|l| id_and_name(l).is_some_and(|(id, _)| id.eq_ignore_ascii_case(&ids.vendor)))?;
    let mut device_name: Option<String> = None;
    for line in &lines[vendor_at + 1..] {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if let Some(sub) = line.strip_prefix("\t\t") {
            let Some(device) = &device_name else {
                continue;
            };
            let wanted = format!("{} {}", ids.subvendor, ids.subdevice);
            if let Some((pair, name)) = sub.split_once("  ")
                && pair.eq_ignore_ascii_case(&wanted)
            {
                return Some(bracketed(name).unwrap_or(device.as_str()).to_string());
            }
        } else if let Some(device) = line.strip_prefix('\t') {
            if device_name.is_some() {
                break;
            }
            if let Some((id, name)) = id_and_name(device)
                && id.eq_ignore_ascii_case(&ids.device)
            {
                device_name = Some(name.to_string());
            }
        } else {
            break;
        }
    }
    device_name
}

/// `"10de  NVIDIA Corporation"` -> `("10de", "NVIDIA Corporation")`.
fn id_and_name(line: &str) -> Option<(&str, &str)> {
    let (id, name) = line.split_once("  ")?;
    (id.len() == 4 && id.bytes().all(|b| b.is_ascii_hexdigit())).then_some((id, name.trim()))
}

/// The text inside the first `[` and a closing `]` at the end.
fn bracketed(name: &str) -> Option<&str> {
    let start = name.find('[')? + 1;
    let inner = &name[start..];
    Some(inner.strip_suffix(']').unwrap_or(inner))
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    const DB: &str = "\
# comment
1002  Advanced Micro Devices, Inc. [AMD/ATI]
\t744c  Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M]
\t\t1da2 e471  Navi 31 [Sapphire Pulse Radeon RX 7900 XTX]
\t\t1043 0001  Plain Subsystem Name
10de  NVIDIA Corporation
\t2684  AD102 [GeForce RTX 4090]
\t2685  Other
C 03  Display controller
";

    struct Tree(PathBuf);

    impl Tree {
        fn new() -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("purrfetch-pci-test-{}-{id}", std::process::id()));
            fs::create_dir_all(path.join("devices")).unwrap();
            fs::write(path.join("pci.ids"), DB).unwrap();
            Self(path)
        }

        fn device(&self, address: &str, class: &str, ids: [&str; 4]) {
            let dir = self.0.join("devices").join(address);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("class"), format!("{class}\n")).unwrap();
            for (file, id) in ["vendor", "device", "subsystem_vendor", "subsystem_device"]
                .iter()
                .zip(ids)
            {
                fs::write(dir.join(file), format!("0x{id}\n")).unwrap();
            }
        }

        fn names(&self) -> Option<Vec<String>> {
            let db = self.0.join("pci.ids");
            let mut names = gpu_names(&self.0.join("devices"), &[Path::new("/nonexistent"), &db])?;
            names.sort();
            Some(names)
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn names_display_controllers_by_subsystem_then_device() {
        let tree = Tree::new();
        tree.device("0000:03:00.0", "0x030000", ["1002", "744c", "1da2", "e471"]);
        tree.device("0000:04:00.0", "0x030200", ["10de", "2684", "10de", "0000"]);
        tree.device("0000:05:00.0", "0x020000", ["10de", "2685", "0000", "0000"]);
        tree.device("0000:06:00.0", "0x038000", ["1002", "744c", "1043", "0001"]);
        assert_eq!(
            tree.names().unwrap(),
            [
                "AD102 [GeForce RTX 4090]",
                "Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M]",
                "Sapphire Pulse Radeon RX 7900 XTX",
            ]
        );
    }

    #[test]
    fn unknown_devices_and_missing_databases_give_nothing() {
        let tree = Tree::new();
        assert_eq!(tree.names(), None);
        tree.device("0000:03:00.0", "0x030000", ["abcd", "0001", "0000", "0000"]);
        assert_eq!(tree.names(), None);
        assert_eq!(
            gpu_names(&tree.0.join("devices"), &[Path::new("/nonexistent")]),
            None
        );
    }
}
