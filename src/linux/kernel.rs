//! The running kernel.

use super::{
    read_trimmed,
    traits::{self, ReadoutError},
};

pub struct KernelReadout;

impl traits::KernelReadout for KernelReadout {
    fn new() -> Self {
        KernelReadout
    }

    fn os_release(&self) -> Result<String, ReadoutError> {
        read_trimmed("/proc/sys/kernel/osrelease")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_on_this_host() {
        use crate::linux::traits::KernelReadout as _;

        assert!(!KernelReadout::new().os_release().unwrap().is_empty());
    }
}
