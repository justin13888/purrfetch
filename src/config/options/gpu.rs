//! Options for the GPU line.

use serde::{Deserialize, Serialize};

probe_options!(
    /// Options for the GPU line (`gpu_brand`, `gpu_type`).
    GpuOptions {
        brand: bool = true,
        gpu_type: GpuType = GpuType::All,
    }
);

impl GpuOptions {
    /// Render the GPU `name`, optionally dropping the leading vendor token.
    pub fn format(&self, name: &str) -> String {
        if self.brand {
            return name.to_string();
        }
        for brand in ["NVIDIA ", "AMD ", "Intel ", "Advanced Micro Devices, Inc. "] {
            if let Some(rest) = name.strip_prefix(brand) {
                return rest.to_string();
            }
        }
        name.to_string()
    }
}

/// GPU filter (`gpu_type`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GpuType {
    #[default]
    All,
    Dedicated,
    Integrated,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_brand_toggle() {
        let on = GpuOptions::with_label("GPU");
        assert_eq!(
            on.format("NVIDIA GeForce RTX 4090"),
            "NVIDIA GeForce RTX 4090"
        );
        let off = GpuOptions {
            brand: false,
            ..Default::default()
        };
        assert_eq!(off.format("NVIDIA GeForce RTX 4090"), "GeForce RTX 4090");
    }
}
