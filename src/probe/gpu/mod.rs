//! GPU names and drivers.

use tracing::debug_span;

use super::{ProbeError, ProbeResultFunction, ProbeResultValue, ProbeValue};
use crate::config::{GpuOptions, GpuType};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(target_os = "macos", test))]
mod macos;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod other;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
use other as platform;

/// Build the GPU probe, filtering by `opts.gpu_type` (all/dedicated/integrated).
pub fn gpu_probe_fn(opts: GpuOptions) -> ProbeResultFunction {
    Box::new(move || {
        let _span = debug_span!("gpu_readout").entered();
        let entries: Vec<ProbeValue> = platform::gpus_list()?
            .into_iter()
            .filter(|name| match opts.gpu_type {
                GpuType::All => true,
                GpuType::Integrated => is_integrated_gpu(name),
                GpuType::Dedicated => !is_integrated_gpu(name),
            })
            .map(ProbeValue::GPU)
            .collect();
        Ok(ProbeResultValue::Multiple(entries))
    })
}

/// Kernel drivers of the display controllers, where the platform exposes them.
pub(super) fn driver() -> Result<String, ProbeError> {
    platform::gpu_driver().ok_or(ProbeError::MetricsUnavailable)
}

/// Use names from a platform's fast source when it resolved every GPU,
/// otherwise run the slower fallback.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn prefer_fast_gpu_models<F>(
    fast_models: Option<Vec<String>>,
    fallback: F,
) -> Result<Vec<String>, ProbeError>
where
    F: FnOnce() -> Result<Vec<String>, ProbeError>,
{
    match fast_models {
        Some(models) => Ok(models),
        None => fallback(),
    }
}

/// Heuristic for whether a GPU name denotes an integrated GPU. Best-effort:
/// matches "Graphics" (Intel/AMD iGPU naming) and common AMD APU codenames.
fn is_integrated_gpu(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("graphics")
        || [
            "raphael", "renoir", "cezanne", "phoenix", "lucienne", "barcelo", "picasso",
        ]
        .iter()
        .any(|c| n.contains(c))
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn incomplete_fast_gpu_models_use_fallback() {
        use std::cell::Cell;

        let called = Cell::new(false);
        let models = prefer_fast_gpu_models(None, || {
            called.set(true);
            Ok(vec!["Fallback GPU".to_string()])
        })
        .unwrap();
        assert!(called.get());
        assert_eq!(models, ["Fallback GPU"]);

        let fast = prefer_fast_gpu_models(Some(vec!["Fast GPU".to_string()]), || {
            panic!("fallback must not run when the fast source is complete")
        })
        .unwrap();
        assert_eq!(fast, ["Fast GPU"]);
    }
}
