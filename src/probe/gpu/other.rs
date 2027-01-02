//! GPU names where purr has no source of its own.

use crate::probe::{ProbeError, general_readout};

/// Other platforms retain libmacchina's GPU implementation.
pub(super) fn gpus_list() -> Result<Vec<String>, ProbeError> {
    use crate::readout::traits::GeneralReadout as _;
    Ok(general_readout().gpus()?)
}

pub(super) fn gpu_driver() -> Option<String> {
    None
}
