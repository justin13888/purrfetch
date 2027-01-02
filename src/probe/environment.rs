//! Values read straight from environment variables.

use super::ProbeError;

pub(super) fn editor() -> Result<String, ProbeError> {
    first_set(["VISUAL", "EDITOR"])
}

pub(super) fn locale() -> Result<String, ProbeError> {
    first_set(["LANG", "LC_ALL"])
}

fn first_set(names: [&str; 2]) -> Result<String, ProbeError> {
    names
        .iter()
        .find_map(|name| std::env::var(name).ok())
        .ok_or(ProbeError::MetricsUnavailable)
}
