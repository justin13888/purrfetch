//! The files a run reads, writes, and cleans up.

use std::{fs, io, path::Path};

use serde_json::Value;

pub(super) fn read_json(path: &Path) -> Result<Value, String> {
    let raw =
        fs::read(path).map_err(|error| format!("could not read {}: {error}", path.display()))?;
    serde_json::from_slice::<Value>(&raw)
        .map_err(|error| format!("could not parse {}: {error}", path.display()))
}

pub(super) fn remove_if_present(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("could not remove {}: {error}", path.display())),
    }
}

pub(super) fn relative_path(repository_root: &Path, path: &Path) -> Result<String, String> {
    path.strip_prefix(repository_root)
        .map(|relative| relative.to_string_lossy().replace('\\', "/"))
        .map_err(|error| {
            format!(
                "{} is not under {}: {error}",
                path.display(),
                repository_root.display()
            )
        })
}
