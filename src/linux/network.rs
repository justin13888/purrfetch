//! Network addresses.

use super::traits::{self, ReadoutError};

pub struct NetworkReadout;

impl traits::NetworkReadout for NetworkReadout {
    fn new() -> Self {
        NetworkReadout
    }

    /// Always an error: purr asks with no interface named, which
    /// libmacchina answers with an error too, so no interface lookup is
    /// carried here for a caller that does not exist.
    fn logical_address(&self, _interface: Option<&str>) -> Result<String, ReadoutError> {
        Err(ReadoutError::Other(
            "Unable to get local IPv4 address.".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_no_address_for_any_interface() {
        use crate::linux::traits::NetworkReadout as _;

        assert!(NetworkReadout::new().logical_address(None).is_err());
        assert!(NetworkReadout::new().logical_address(Some("lo")).is_err());
    }
}
