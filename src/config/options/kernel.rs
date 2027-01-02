//! Options for the kernel line.

use serde::{Deserialize, Serialize};

probe_options!(
    /// Options for the kernel line (`kernel_shorthand`).
    KernelOptions {
        shorthand: bool = true
    }
);

impl KernelOptions {
    /// Render the kernel `version`, prepending the kernel name when
    /// `kernel_shorthand` is off.
    pub fn format(&self, version: &str) -> String {
        if self.shorthand {
            version.to_string()
        } else {
            let name = if cfg!(target_os = "macos") {
                "Darwin"
            } else if cfg!(target_os = "windows") {
                "Windows NT"
            } else {
                "Linux"
            };
            format!("{name} {version}")
        }
    }
}
