//! Native Linux system readouts.
//!
//! These replace libmacchina on Linux so the Linux binary carries only
//! MIT-compatible code and loads no system library at runtime: everything is
//! read from `/proc`, `/sys`, and the files package managers keep, through
//! libc system calls, or, where the platform offers nothing else, by running
//! a program with fixed arguments. Each readout keeps the behaviour of the
//! libmacchina 8.1 readout it replaces unless its documentation says
//! otherwise, and the module mirrors libmacchina's paths (`linux::X`,
//! `linux::traits::X`) so [`crate::readout`] can point at either.

mod accounts;
mod battery;
mod cpu;
mod display;
mod general;
mod kernel;
mod memory;
mod mounts;
mod network;
mod os_release;
mod packages;
mod pci;
mod process;
mod product;
mod sqlite;
#[cfg(test)]
mod testing;
pub mod traits;
mod wm;

use std::{fs, path::Path};

pub use accounts::users;
pub use battery::BatteryReadout;
pub use general::GeneralReadout;
pub use kernel::KernelReadout;
pub use memory::MemoryReadout;
pub use mounts::{Mount, mounts};
pub use network::NetworkReadout;
pub use packages::PackageReadout;
pub use product::ProductReadout;
use traits::ReadoutError;

fn read_trimmed(path: impl AsRef<Path>) -> Result<String, ReadoutError> {
    let content = fs::read_to_string(path)?;
    Ok(content.strip_suffix('\n').unwrap_or(&content).to_string())
}
