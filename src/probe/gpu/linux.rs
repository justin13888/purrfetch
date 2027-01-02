//! GPU names and drivers from sysfs, udev, and the PCI ID database.

use tracing::debug_span;

use super::prefer_fast_gpu_models;
use crate::probe::{ProbeError, general_readout};

pub(super) fn gpus_list() -> Result<Vec<String>, ProbeError> {
    use crate::readout::traits::GeneralReadout as _;

    let udev_models = {
        let _span = debug_span!("gpu_udev").entered();
        linux_gpu_models_from_udev(
            std::path::Path::new("/sys/bus/pci/devices"),
            std::path::Path::new("/run/udev/data"),
        )
    };
    prefer_fast_gpu_models(udev_models, || {
        let _span = debug_span!("gpu_pci_ids_fallback").entered();
        Ok(general_readout().gpus()?)
    })
}

/// Kernel driver(s) bound to the display controller(s), read from sysfs
/// (the `driver` symlink of each PCI device with class `0x03xx`). Returns e.g.
/// "amdgpu" or "i915, nvidia". Linux-only.
pub(super) fn gpu_driver() -> Option<String> {
    use std::fs;
    let mut drivers: Vec<String> = Vec::new();
    for entry in fs::read_dir("/sys/bus/pci/devices").ok()?.flatten() {
        let path = entry.path();
        let Ok(class) = fs::read_to_string(path.join("class")) else {
            continue;
        };
        // 0x03xxxx = display controller (VGA / 3D / other display).
        if !class.trim_start().starts_with("0x03") {
            continue;
        }
        if let Ok(link) = fs::read_link(path.join("driver"))
            && let Some(name) = link.file_name()
        {
            let d = name.to_string_lossy().to_string();
            if !drivers.contains(&d) {
                drivers.push(d);
            }
        }
    }
    (!drivers.is_empty()).then(|| drivers.join(", "))
}

/// Read names for every PCI display controller from udev's already-populated
/// database. `None` requests the slower `pci.ids` fallback; this includes
/// partial results so a missing udev record never silently drops a GPU.
fn linux_gpu_models_from_udev(
    pci_devices: &std::path::Path,
    udev_data: &std::path::Path,
) -> Option<Vec<String>> {
    let mut models = Vec::new();
    for entry in std::fs::read_dir(pci_devices).ok()? {
        let entry = entry.ok()?;
        let class = std::fs::read_to_string(entry.path().join("class")).ok()?;
        if !is_display_controller_class(&class) {
            continue;
        }

        let address = entry.file_name().into_string().ok()?;
        let data = std::fs::read_to_string(udev_data.join(format!("+pci:{address}"))).ok()?;
        models.push(parse_udev_gpu_model(&data)?);
    }
    (!models.is_empty()).then_some(models)
}

/// Parse the model name populated by udev's PCI database lookup.
fn parse_udev_gpu_model(data: &str) -> Option<String> {
    data.lines().find_map(|line| {
        line.strip_prefix("E:ID_MODEL_FROM_DATABASE=")
            .map(str::trim)
            .filter(|model| !model.is_empty())
            .map(str::to_string)
    })
}

fn is_display_controller_class(class: &str) -> bool {
    class.trim().to_ascii_lowercase().starts_with("0x03")
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    use super::*;

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    struct TempTree(PathBuf);

    impl TempTree {
        fn new() -> Self {
            let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("purrfetch-gpu-test-{}-{id}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempTree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn recognizes_pci_display_classes() {
        assert!(is_display_controller_class("0x030000\n"));
        assert!(is_display_controller_class("  0X030200"));
        assert!(!is_display_controller_class("0x020000\n"));
        assert!(!is_display_controller_class(""));
    }

    #[test]
    fn parses_nonempty_udev_model() {
        let data = "E:ID_VENDOR_FROM_DATABASE=AMD\n\
                E:ID_MODEL_FROM_DATABASE=Navi 31 [Radeon RX 7900 XT]\n";
        assert_eq!(
            parse_udev_gpu_model(data).as_deref(),
            Some("Navi 31 [Radeon RX 7900 XT]")
        );
        assert_eq!(parse_udev_gpu_model("E:ID_MODEL_FROM_DATABASE=  "), None);
        assert_eq!(parse_udev_gpu_model("E:PCI_ID=1002:744C"), None);
    }

    #[test]
    fn reads_all_gpu_models_and_ignores_other_pci_devices() {
        let tree = TempTree::new();
        let pci = tree.0.join("pci");
        let udev = tree.0.join("udev");
        fs::create_dir_all(pci.join("0000:03:00.0")).unwrap();
        fs::create_dir_all(pci.join("0000:04:00.0")).unwrap();
        fs::create_dir_all(pci.join("0000:05:00.0")).unwrap();
        fs::create_dir_all(&udev).unwrap();
        fs::write(pci.join("0000:03:00.0/class"), "0x030000\n").unwrap();
        fs::write(pci.join("0000:04:00.0/class"), "0x030200\n").unwrap();
        fs::write(pci.join("0000:05:00.0/class"), "0x020000\n").unwrap();
        fs::write(
            udev.join("+pci:0000:03:00.0"),
            "E:ID_MODEL_FROM_DATABASE=Discrete GPU\n",
        )
        .unwrap();
        fs::write(
            udev.join("+pci:0000:04:00.0"),
            "E:ID_MODEL_FROM_DATABASE=Integrated GPU\n",
        )
        .unwrap();

        let mut models = linux_gpu_models_from_udev(&pci, &udev).unwrap();
        models.sort();
        assert_eq!(models, ["Discrete GPU", "Integrated GPU"]);
    }
}
