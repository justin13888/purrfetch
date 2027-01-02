pub mod ascii;
pub mod cli;
pub mod config;
#[cfg(feature = "example")]
pub mod demo;
#[cfg(target_os = "linux")]
pub mod linux;
pub mod probe;
pub mod renderer;
pub mod term;
pub mod version;

// `readout` is the system readouts behind most probes: the readout types,
// their traits under `readout::traits`, and `ReadoutError`. Every probe and
// renderer names them through this path, so a platform can swap in its own
// implementation without touching the call sites. Linux uses purr's native
// readouts (`linux`); every other platform uses libmacchina's.
#[cfg(not(target_os = "linux"))]
pub use libmacchina as readout;
#[cfg(target_os = "linux")]
pub use linux as readout;
