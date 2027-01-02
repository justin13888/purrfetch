//! Display modes, from `/sys/class/drm`.

use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};

/// The first line of every DRM connector's `modes`: each connected
/// output's preferred mode.
pub(super) fn drm_resolutions(drm: &Path) -> Option<String> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linux::testing::TempDir;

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
}
