//! The machine's vendor and product, from DMI.

use super::{
    read_trimmed,
    traits::{self, ReadoutError},
};

pub struct ProductReadout;

impl traits::ProductReadout for ProductReadout {
    fn new() -> Self {
        ProductReadout
    }

    fn vendor(&self) -> Result<String, ReadoutError> {
        read_trimmed("/sys/class/dmi/id/sys_vendor")
    }

    fn family(&self) -> Result<String, ReadoutError> {
        read_trimmed("/sys/class/dmi/id/product_family")
    }

    fn product(&self) -> Result<String, ReadoutError> {
        read_trimmed("/sys/class/dmi/id/product_name")
    }
}
