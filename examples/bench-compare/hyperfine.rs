//! Timing the tools with hyperfine, and reading its results.

use std::{path::Path, process::Command};

use serde::Serialize;
use serde_json::Value;

use super::{process::capture_version, tools::AvailableTool};

pub(super) const WARMUP_RUNS: u32 = 5;

pub(super) const MINIMUM_RUNS: u32 = 20;

/// Per-tool hyperfine statistics; wall times in ms, peak RSS only from hyperfine 2 or newer.
#[derive(Debug, PartialEq, Serialize)]
pub(super) struct ToolSummary {
    pub(super) name: String,
    pub(super) median_ms: f64,
    pub(super) mean_ms: f64,
    pub(super) stddev_ms: f64,
    pub(super) min_ms: f64,
    pub(super) max_ms: f64,
    pub(super) peak_rss_median_bytes: Option<u64>,
}

pub(super) fn required_hyperfine_version() -> Result<String, String> {
    capture_version("hyperfine", &["--version"]).ok_or_else(|| {
        "hyperfine is required but unavailable; install it from https://github.com/sharkdp/hyperfine"
            .into()
    })
}

pub(super) fn run_hyperfine(
    tools: &[AvailableTool],
    json_output: &Path,
    markdown_output: &Path,
) -> Result<(), String> {
    let mut command = Command::new("hyperfine");
    command
        .arg("--warmup")
        .arg(WARMUP_RUNS.to_string())
        .arg("--min-runs")
        .arg(MINIMUM_RUNS.to_string())
        .arg("--shell=none")
        .arg("--output=pipe")
        .arg("--export-json")
        .arg(json_output)
        .arg("--export-markdown")
        .arg(markdown_output);

    for tool in tools {
        command
            .arg("--command-name")
            .arg(tool.name)
            .arg(&tool.command);
    }

    let status = command
        .status()
        .map_err(|error| format!("could not start hyperfine: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("hyperfine failed with {status}"))
    }
}

/// Reads hyperfine 1.x (flat `mean`/`median` in seconds) and 2.x (`summary.<metric>`) exports.
pub(super) fn hyperfine_summaries(document: &Value) -> Vec<ToolSummary> {
    document
        .get("results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|result| {
            let name = result
                .get("name")
                .or_else(|| result.get("command"))?
                .as_str()?;
            let wall = result.pointer("/summary/time_wall_clock").unwrap_or(result);
            let milliseconds = |key: &str| Some(wall.get(key)?.as_f64()? * 1000.0);
            Some(ToolSummary {
                name: name.to_owned(),
                median_ms: milliseconds("median")?,
                mean_ms: milliseconds("mean")?,
                stddev_ms: milliseconds("stddev").unwrap_or(0.0),
                min_ms: milliseconds("min")?,
                max_ms: milliseconds("max")?,
                peak_rss_median_bytes: result
                    .pointer("/summary/memory_peak_resident/median")
                    .and_then(Value::as_f64)
                    .map(|bytes| bytes as u64),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_hyperfine_2_summaries() {
        let document = serde_json::json!({"results": [
            {"command": "target/release/purr --stdout", "name": "purr", "summary": {
                "time_wall_clock": {"unit": "second", "mean": 0.006, "stddev": 0.002,
                    "median": 0.005, "min": 0.004, "max": 0.03},
                "memory_peak_resident": {"unit": "byte", "median": 7864320.0},
            }},
            {"name": "broken", "summary": {}},
        ]});

        let summaries = hyperfine_summaries(&document);
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].name, "purr");
        assert!((summaries[0].median_ms - 5.0).abs() < 1e-9);
        assert!((summaries[0].max_ms - 30.0).abs() < 1e-9);
        assert_eq!(summaries[0].peak_rss_median_bytes, Some(7_864_320));
    }

    #[test]
    fn reads_hyperfine_1_results_without_memory() {
        let document = serde_json::json!({"results": [
            {"command": "fastfetch", "mean": 0.0125, "stddev": 0.001, "median": 0.0125,
                "min": 0.01, "max": 0.02},
        ]});

        let summaries = hyperfine_summaries(&document);
        assert_eq!(summaries[0].name, "fastfetch");
        assert_eq!(summaries[0].median_ms, 12.5);
        assert_eq!(summaries[0].peak_rss_median_bytes, None);
    }
}
