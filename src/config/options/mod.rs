//! Per-probe options.
//!
//! Each probe carries a small options struct: a `label` plus the
//! neofetch-style tunables that apply to it. Each module here holds one
//! probe's options together with how they format its value.

use serde::{Deserialize, Serialize};

/// Generate an options struct, its neofetch defaults, and a `Deserialize` impl
/// that accepts either a bare label string (`OS = "OS"`) or a full options
/// table (`{ label = "OS", … }`), so the terse form stays available while rich
/// options are opt-in.
macro_rules! probe_options {
    ($(#[$m:meta])* $name:ident { $($field:ident : $ty:ty = $default:expr),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Debug, Serialize)]
        pub struct $name {
            pub label: String,
            $(pub $field: $ty,)*
        }

        impl Default for $name {
            fn default() -> Self {
                Self { label: String::new(), $($field: $default,)* }
            }
        }

        impl $name {
            /// Construct with the given label and neofetch-default options.
            // `..Default::default()` is redundant for option-less probes (only `label`).
            #[allow(clippy::needless_update)]
            pub fn with_label(label: &str) -> Self {
                Self { label: label.to_string(), ..Default::default() }
            }
        }

        impl From<String> for $name {
            #[allow(clippy::needless_update)]
            fn from(label: String) -> Self {
                Self { label, ..Default::default() }
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
                // Mirror struct used for the table form; container `default` so a
                // partial table fills the rest from the neofetch defaults.
                #[derive(Deserialize)]
                #[serde(default)]
                struct Full { label: String, $($field: $ty,)* }
                impl Default for Full {
                    fn default() -> Self { Self { label: String::new(), $($field: $default,)* } }
                }

                struct OptVisitor;
                impl<'de> serde::de::Visitor<'de> for OptVisitor {
                    type Value = $name;
                    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                        f.write_str("a label string or an options table")
                    }
                    fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<$name, E> {
                        Ok($name::with_label(s))
                    }
                    fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<$name, A::Error> {
                        let Full { label, $($field,)* } =
                            Full::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
                        Ok($name { label, $($field,)* })
                    }
                }
                de.deserialize_any(OptVisitor)
            }
        }
    };
}

mod cpu;
mod desktop;
mod disk;
mod distro;
mod gpu;
mod kernel;
mod memory;
mod packages;
mod resolution;
mod shell;
mod song;
mod uptime;

pub use cpu::{CoresMode, CpuOptions, SpeedType};
pub use desktop::DeOptions;
pub use disk::{DiskOptions, DiskSubtitle};
pub use distro::{DistroOptions, Shorthand};
pub use gpu::{GpuOptions, GpuType};
pub use kernel::KernelOptions;
pub use memory::{MemoryOptions, MemoryUnit};
pub use packages::{PackageDisplay, PackagesOptions};
pub use resolution::ResolutionOptions;
pub use shell::ShellOptions;
pub use song::SongOptions;
pub use uptime::{UptimeFormat, UptimeOptions};

probe_options!(
    /// A probe with no neofetch options beyond its label.
    LabeledOptions {}
);
