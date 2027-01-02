//! Where purr spends its time: cold runs of a build that traces its spans.

use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde::Serialize;
use serde_json::Value;

use super::{
    files::{read_json, remove_if_present},
    process::output_detail,
};

pub(super) const TRACE_RUNS: usize = 20;

/// Separate target directory so the traced build never replaces the binary hyperfine timed.
const TRACE_TARGET_DIRECTORY: &str = "target/bench-profile";

#[derive(Debug, PartialEq, Serialize)]
pub(super) struct SpanTiming {
    pub(super) span: String,
    pub(super) median_ms: f64,
    pub(super) p95_ms: f64,
    pub(super) samples: usize,
}

pub(super) fn build_traced_purr(repository_root: &Path) -> Result<PathBuf, String> {
    let status = Command::new("cargo")
        .args([
            "build",
            "--release",
            "--locked",
            "--features",
            "profile",
            "--bin",
            "purr",
            "--target-dir",
            TRACE_TARGET_DIRECTORY,
        ])
        .status()
        .map_err(|error| format!("could not start cargo: {error}"))?;
    if !status.success() {
        return Err(format!("traced cargo build failed with {status}"));
    }
    Ok(repository_root.join(format!(
        "{TRACE_TARGET_DIRECTORY}/release/purr{}",
        env::consts::EXE_SUFFIX
    )))
}

/// Runs the traced build cold, once per process, and aggregates every span it records.
pub(super) fn measure_spans(
    traced_purr: &Path,
    arguments: &[String],
    trace_directory: &Path,
) -> Result<Vec<SpanTiming>, String> {
    fs::create_dir_all(trace_directory)
        .map_err(|error| format!("could not create {}: {error}", trace_directory.display()))?;
    let trace_file = trace_directory.join("purr-trace.json");
    let mut samples = BTreeMap::<String, Vec<f64>>::new();

    for _ in 0..TRACE_RUNS {
        remove_if_present(&trace_file)?;
        // purr writes purr-trace.json into its working directory; stdout is drained like hyperfine.
        let output = Command::new(traced_purr)
            .args(arguments)
            .current_dir(trace_directory)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|error| format!("could not start {}: {error}", traced_purr.display()))?;
        if !output.status.success() {
            return Err(format!(
                "traced purr exited with {}{}",
                output.status,
                output_detail(&output)
            ));
        }
        for (span, duration_ms) in parse_trace(&read_json(&trace_file)?)? {
            samples.entry(span).or_default().push(duration_ms);
        }
    }
    remove_if_present(&trace_file)?;

    Ok(summarize_spans(samples))
}

/// Pairs Chrome trace `B`/`E` events per thread into `(span label, duration in ms)`.
fn parse_trace(document: &Value) -> Result<Vec<(String, f64)>, String> {
    let events = document
        .as_array()
        .ok_or_else(|| "trace is not a JSON array".to_string())?;
    let mut open = BTreeMap::<u64, Vec<(String, f64)>>::new();
    let mut durations = Vec::new();

    for event in events {
        let (Some(phase), Some(thread), Some(timestamp)) = (
            event.get("ph").and_then(Value::as_str),
            event.get("tid").and_then(Value::as_u64),
            event.get("ts").and_then(Value::as_f64),
        ) else {
            continue;
        };
        match phase {
            "B" => open
                .entry(thread)
                .or_default()
                .push((span_label(event), timestamp)),
            "E" => {
                if let Some((label, start)) = open.get_mut(&thread).and_then(Vec::pop) {
                    durations.push((label, (timestamp - start) / 1000.0));
                }
            }
            _ => {}
        }
    }
    Ok(durations)
}

/// `probe: CPU`, `subprocess: sw_vers`, or the bare span name when it carries no fields.
fn span_label(event: &Value) -> String {
    let name = event.get("name").and_then(Value::as_str).unwrap_or("?");
    let fields = event
        .get("args")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(key, _)| key.as_str() != "message")
        .filter_map(|(_, value)| value.as_str())
        .map(|value| value.trim_matches('"'))
        .collect::<Vec<_>>();
    if fields.is_empty() {
        name.to_owned()
    } else {
        format!("{name}: {}", fields.join(", "))
    }
}

/// Slowest median first, so the probes that bound a run lead the table.
fn summarize_spans(samples: BTreeMap<String, Vec<f64>>) -> Vec<SpanTiming> {
    let mut spans = samples
        .into_iter()
        .map(|(span, mut durations)| {
            durations.sort_by(f64::total_cmp);
            SpanTiming {
                span,
                median_ms: nearest_rank(&durations, 50),
                p95_ms: nearest_rank(&durations, 95),
                samples: durations.len(),
            }
        })
        .collect::<Vec<_>>();
    spans.sort_by(|left, right| right.median_ms.total_cmp(&left.median_ms));
    spans
}

/// Nearest-rank percentile of an ascending, non-empty slice.
fn nearest_rank<T: Copy>(sorted: &[T], percent: usize) -> T {
    let rank = (percent * sorted.len()).div_ceil(100).max(1);
    sorted[rank - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_nearest_rank_percentiles() {
        let values = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        assert_eq!(nearest_rank(&values, 50), 5);
        assert_eq!(nearest_rank(&values, 95), 10);
        assert_eq!(nearest_rank(&[7], 50), 7);
    }

    #[test]
    fn pairs_trace_spans_per_thread() {
        let trace = serde_json::json!([
            {"ph": "M", "pid": 1, "tid": 0, "name": "thread_name", "args": {"name": "main"}},
            {"ph": "B", "pid": 1, "tid": 1, "ts": 100.0, "name": "probe", "args": {"name": "GPU"}},
            {"ph": "B", "pid": 1, "tid": 2, "ts": 150.0, "name": "init_readout", "args": {"kind": "\"general\""}},
            {"ph": "B", "pid": 1, "tid": 1, "ts": 200.0, "name": "gpu_udev"},
            {"ph": "i", "pid": 1, "tid": 1, "ts": 250.0, "name": "event", "args": {"message": "hi"}},
            {"ph": "E", "pid": 1, "tid": 1, "ts": 1200.0, "name": "gpu_udev"},
            {"ph": "E", "pid": 1, "tid": 2, "ts": 650.0, "name": "init_readout", "args": {"kind": "\"general\""}},
            {"ph": "E", "pid": 1, "tid": 1, "ts": 2100.0, "name": "probe", "args": {"name": "GPU"}},
        ]);

        assert_eq!(
            parse_trace(&trace).unwrap(),
            vec![
                ("gpu_udev".to_string(), 1.0),
                ("init_readout: general".to_string(), 0.5),
                ("probe: GPU".to_string(), 2.0),
            ]
        );
        assert!(parse_trace(&serde_json::json!({})).is_err());
    }

    #[test]
    fn summarizes_spans_slowest_first() {
        let spans = summarize_spans(BTreeMap::from([
            ("probe: CPU".to_string(), vec![1.0, 3.0, 2.0]),
            ("probe: GPU".to_string(), vec![9.0]),
        ]));

        assert_eq!(spans[0].span, "probe: GPU");
        assert_eq!(
            spans[1],
            SpanTiming {
                span: "probe: CPU".into(),
                median_ms: 2.0,
                p95_ms: 3.0,
                samples: 3,
            }
        );
    }
}
