//! Sample results shared by the tests.

use std::collections::BTreeMap;

use super::{
    budget::evaluate_budget,
    context::{
        BenchmarkContext, OUTPUT_MODE, PlatformContext, SamplingContext, SkippedTool, ToolContext,
    },
    hyperfine::{MINIMUM_RUNS, ToolSummary, WARMUP_RUNS},
    report::Measurements,
    spans::{SpanTiming, TRACE_RUNS},
};

pub(super) fn summary(name: &str, median_ms: f64) -> ToolSummary {
    ToolSummary {
        name: name.into(),
        median_ms,
        mean_ms: median_ms + 0.5,
        stddev_ms: 1.0,
        min_ms: median_ms - 1.0,
        max_ms: median_ms + 2.0,
        peak_rss_median_bytes: None,
    }
}

pub(super) fn context() -> BenchmarkContext {
    BenchmarkContext {
        platform: PlatformContext {
            os: "linux",
            family: "unix",
            architecture: "x86_64",
            logical_cpus: 8,
        },
        host: BTreeMap::from([("cpu".into(), "Test CPU".into())]),
        sampling: SamplingContext {
            warmup_runs: WARMUP_RUNS,
            minimum_runs: MINIMUM_RUNS,
            output_mode: OUTPUT_MODE,
            timing_scope: "process completion after stdout is fully drained",
        },
        tools: vec![ToolContext {
            name: "purr",
            version: "purr 1.0.0".into(),
            command: "target/release/purr --no-config".into(),
        }],
        skipped: vec![SkippedTool {
            name: "neofetch",
            reason: "executable not found".into(),
        }],
    }
}

pub(super) fn measurements() -> Measurements {
    let tools = vec![
        ToolSummary {
            peak_rss_median_bytes: Some(8 * 1024 * 1024),
            ..summary("purr", 12.0)
        },
        summary("fastfetch", 20.0),
        summary("neowofetch", 600.0),
    ];
    Measurements {
        purr_binary_bytes: 6_793_656,
        verdict: evaluate_budget(&tools).unwrap(),
        tools,
        trace_runs: TRACE_RUNS,
        spans: vec![SpanTiming {
            span: "probe: GPU".into(),
            median_ms: 4.5,
            p95_ms: 6.25,
            samples: 20,
        }],
        span_error: None,
    }
}
