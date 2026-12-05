pub mod ascii;
pub mod cli;
pub mod config;
#[cfg(feature = "example")]
pub mod demo;
pub mod probe;
pub mod renderer;
pub mod version;

/// The system readouts behind most probes: the readout types, their traits
/// under `readout::traits`, and `ReadoutError`. Every probe and renderer names
/// them through this path, so a platform can swap in its own implementation
/// without touching the call sites.
pub use libmacchina as readout;
