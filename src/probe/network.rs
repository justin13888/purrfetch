//! Network addresses.

use super::ProbeError;

/// neofetch reads `ipconfig getifaddr en0` (then en1).
#[cfg(target_os = "macos")]
pub(super) fn local_ip() -> Result<String, ProbeError> {
    use super::command::run_command;

    run_command("ipconfig", &["getifaddr", "en0"])
        .or_else(|_| run_command("ipconfig", &["getifaddr", "en1"]))
}

#[cfg(not(target_os = "macos"))]
pub(super) fn local_ip() -> Result<String, ProbeError> {
    use crate::readout::traits::NetworkReadout as _;

    Ok(super::network_readout().logical_address(None)?)
}
