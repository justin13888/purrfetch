//! Options for the CPU line.

use serde::{Deserialize, Serialize};

probe_options!(
    /// Options for the CPU line (`cpu_brand`, `cpu_cores`, `cpu_speed`, …).
    CpuOptions {
        brand: bool = true,
        cores: CoresMode = CoresMode::Logical,
        speed: bool = true,
        speed_type: SpeedType = SpeedType::BiosLimit,
        speed_shorthand: bool = false,
    }
);

/// CPU core-count style (`cpu_cores`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CoresMode {
    #[default]
    Logical,
    Physical,
    Off,
}

/// Which sysfs frequency to report (`speed_type`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeedType {
    #[default]
    BiosLimit,
    ScalingCurFreq,
    ScalingMinFreq,
    ScalingMaxFreq,
}
