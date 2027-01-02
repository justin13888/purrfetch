//! The machine, tools, and sampling a result belongs to.

use std::{collections::BTreeMap, env};

use serde::Serialize;
use serde_json::Value;

use super::{
    hyperfine::{MINIMUM_RUNS, WARMUP_RUNS},
    process::run_captured,
    tools::AvailableTool,
};

pub(super) const OUTPUT_MODE: &str = "pipe";

#[derive(Debug, Serialize)]
pub(super) struct BenchmarkContext {
    pub(super) platform: PlatformContext,
    pub(super) host: BTreeMap<String, String>,
    pub(super) sampling: SamplingContext,
    pub(super) tools: Vec<ToolContext>,
    pub(super) skipped: Vec<SkippedTool>,
}

#[derive(Debug, Serialize)]
pub(super) struct PlatformContext {
    pub(super) os: &'static str,
    pub(super) family: &'static str,
    pub(super) architecture: &'static str,
    pub(super) logical_cpus: usize,
}

#[derive(Debug, Serialize)]
pub(super) struct SamplingContext {
    pub(super) warmup_runs: u32,
    pub(super) minimum_runs: u32,
    pub(super) output_mode: &'static str,
    pub(super) timing_scope: &'static str,
}

#[derive(Debug, Serialize)]
pub(super) struct ToolContext {
    pub(super) name: &'static str,
    pub(super) version: String,
    pub(super) command: String,
}

#[derive(Debug, Serialize)]
pub(super) struct SkippedTool {
    pub(super) name: &'static str,
    pub(super) reason: String,
}

impl BenchmarkContext {
    pub(super) fn new(
        purr_executable: &str,
        tools: Vec<AvailableTool>,
        skipped: Vec<SkippedTool>,
    ) -> Self {
        Self {
            platform: PlatformContext {
                os: env::consts::OS,
                family: env::consts::FAMILY,
                architecture: env::consts::ARCH,
                logical_cpus: std::thread::available_parallelism()
                    .map(usize::from)
                    .unwrap_or(1),
            },
            host: collect_host_context(purr_executable),
            sampling: SamplingContext {
                warmup_runs: WARMUP_RUNS,
                minimum_runs: MINIMUM_RUNS,
                output_mode: OUTPUT_MODE,
                timing_scope: "process completion after stdout is fully drained",
            },
            tools: tools
                .into_iter()
                .map(|tool| ToolContext {
                    name: tool.name,
                    version: tool.version,
                    command: tool.command,
                })
                .collect(),
            skipped,
        }
    }
}

fn collect_host_context(purr_executable: &str) -> BTreeMap<String, String> {
    let mut host = BTreeMap::new();
    let arguments = vec!["--no-config".into(), "--json".into()];
    let Ok(output) = run_captured(purr_executable, &arguments) else {
        return host;
    };
    let Ok(document) = serde_json::from_slice::<Value>(&output.stdout) else {
        return host;
    };

    if let Some(distro) = document.get("distro").and_then(Value::as_str) {
        host.insert("distro".into(), distro.into());
    }

    let Some(probes) = document.get("probes").and_then(Value::as_array) else {
        return host;
    };
    for probe in probes {
        let Some(identifier) = probe.get("id").and_then(Value::as_str) else {
            continue;
        };
        if !matches!(identifier, "model" | "kernel" | "cpu" | "memory") {
            continue;
        }
        if let Some(value) = probe.get("value").and_then(Value::as_str) {
            host.insert(identifier.into(), value.into());
        }
    }
    host
}
