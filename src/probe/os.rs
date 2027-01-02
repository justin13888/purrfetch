//! The operating system's name.

use super::ProbeError;

/// macOS: built the way neofetch does, as the codename ("macOS" for modern
/// releases) + `sw_vers` product version + build. `DistroOptions` appends the
/// architecture later.
#[cfg(target_os = "macos")]
pub(super) fn name() -> Result<String, ProbeError> {
    use super::command::sw_vers;

    let version = sw_vers("-productVersion")?;
    let build = sw_vers("-buildVersion")?;
    Ok(format!("macOS {version} {build}"))
}

/// The readouts' `os_name` is unimplemented on Linux, so fall back to the
/// distribution pretty-name (e.g. "Fedora Linux 44 (Silverblue)").
/// `DistroOptions` applies the architecture and shorthand later.
#[cfg(not(target_os = "macos"))]
pub(super) fn name() -> Result<String, ProbeError> {
    use super::general_readout;
    use crate::readout::traits::GeneralReadout as _;

    Ok(general_readout()
        .os_name()
        .or_else(|_| general_readout().distribution())?)
}
