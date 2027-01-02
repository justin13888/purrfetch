//! Options for the disk line.

use serde::{Deserialize, Serialize};

use std::path::Path;

probe_options!(
    /// Options for the disk line (`disk_show`, `disk_subtitle`, `disk_percent`).
    /// Empty `show` means every mount point (neofetch defaults to `/`).
    DiskOptions {
        show: Vec<String> = Vec::new(),
        subtitle: DiskSubtitle = DiskSubtitle::Mount,
        percent: bool = true,
    }
);

impl DiskOptions {
    /// Render a disk line: an optional `(subtitle)` prefix (mount/name/dir), the
    /// used/total size in GiB, and an optional usage percentage.
    pub fn format(&self, mount: &Path, name: &str, used: u64, total: u64) -> String {
        let gib = |b: u64| (b as f64 / (1024.0 * 1024.0 * 1024.0)).round() as u64;
        let subtitle = match self.subtitle {
            DiskSubtitle::Mount => Some(mount.display().to_string()),
            DiskSubtitle::Name => Some(name.to_string()),
            DiskSubtitle::Dir => Some(
                mount
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string())
                    .unwrap_or_else(|| mount.display().to_string()),
            ),
            DiskSubtitle::None => None,
        };
        let mut s = String::new();
        if let Some(sub) = subtitle.filter(|s| !s.is_empty()) {
            s.push_str(&format!("({sub}) "));
        }
        s.push_str(&format!("{} G / {} G", gib(used), gib(total)));
        if self.percent && total > 0 {
            let pct = (used as f64 / total as f64 * 100.0).round() as u64;
            s.push_str(&format!(" ({pct}%)"));
        }
        s
    }
}

/// Disk line subtitle (`disk_subtitle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiskSubtitle {
    #[default]
    Mount,
    Name,
    Dir,
    None,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_subtitle_and_percent() {
        let gib = 1024u64 * 1024 * 1024;
        let default = DiskOptions::with_label("Disk"); // subtitle = mount, percent = true
        assert_eq!(
            default.format(Path::new("/"), "/dev/sda1", 42 * gib, 256 * gib),
            "(/) 42 G / 256 G (16%)"
        );
        let bare = DiskOptions {
            subtitle: DiskSubtitle::None,
            percent: false,
            ..Default::default()
        };
        assert_eq!(
            bare.format(Path::new("/"), "/dev/sda1", 42 * gib, 256 * gib),
            "42 G / 256 G"
        );
    }
}
