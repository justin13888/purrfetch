//! Writing the results as JSON and Markdown.

use std::{fs, path::Path};

use serde::Serialize;
use serde_json::Value;

use super::{
    budget::{BudgetVerdict, verdict_lines},
    context::BenchmarkContext,
    hyperfine::ToolSummary,
    spans::SpanTiming,
};

#[derive(Debug, Serialize)]
pub(super) struct Measurements {
    pub(super) purr_binary_bytes: u64,
    pub(super) tools: Vec<ToolSummary>,
    pub(super) trace_runs: usize,
    pub(super) spans: Vec<SpanTiming>,
    /// Why the span phase produced nothing; it never discards the hyperfine results.
    pub(super) span_error: Option<String>,
    pub(super) verdict: BudgetVerdict,
}

pub(super) fn enrich_json(
    mut document: Value,
    destination: &Path,
    hyperfine_version: &str,
    context: &BenchmarkContext,
    measurements: &Measurements,
) -> Result<(), String> {
    inject_json_context(&mut document, hyperfine_version, context, measurements)?;

    let rendered = serde_json::to_string_pretty(&document)
        .map_err(|error| format!("could not serialize benchmark results: {error}"))?;
    fs::write(destination, format!("{rendered}\n"))
        .map_err(|error| format!("could not write {}: {error}", destination.display()))
}

fn inject_json_context(
    document: &mut Value,
    hyperfine_version: &str,
    context: &BenchmarkContext,
    measurements: &Measurements,
) -> Result<(), String> {
    let object = document
        .as_object_mut()
        .ok_or_else(|| "hyperfine JSON output was not an object".to_string())?;

    // hyperfine 2 owns the top-level `schema_version`, so this file's own version has its own key.
    object.insert("bench_schema_version".into(), Value::from(2));
    object.insert(
        "hyperfine_version".into(),
        Value::from(hyperfine_version.to_owned()),
    );
    object.insert(
        "context".into(),
        serde_json::to_value(context)
            .map_err(|error| format!("could not serialize benchmark context: {error}"))?,
    );
    object.insert(
        "measurements".into(),
        serde_json::to_value(measurements)
            .map_err(|error| format!("could not serialize measurements: {error}"))?,
    );
    Ok(())
}

pub(super) fn enrich_markdown(
    source: &Path,
    destination: &Path,
    hyperfine_version: &str,
    context: &BenchmarkContext,
    measurements: &Measurements,
) -> Result<(), String> {
    let results = fs::read_to_string(source)
        .map_err(|error| format!("could not read {}: {error}", source.display()))?;
    let rendered = render_markdown(&results, hyperfine_version, context, measurements);
    fs::write(destination, rendered)
        .map_err(|error| format!("could not write {}: {error}", destination.display()))
}

fn render_markdown(
    results: &str,
    hyperfine_version: &str,
    context: &BenchmarkContext,
    measurements: &Measurements,
) -> String {
    let mut markdown = format!(
        "# Competitive benchmark results\n\n\
         The wall-time results cover process completion after each command's stdout is fully \
         drained. They do not report time-to-first-paint. Span timings come from a separate \
         `profile`-feature build of purr.\n\n\
         ## Context\n\n\
         - Platform: `{os}/{architecture}` (`{family}`), {logical_cpus} logical CPUs\n\
         - Sampling: {warmups} warmups, at least {minimum} measured runs\n\
         - Output handling: `{output_mode}`\n\
         - Hyperfine: `{hyperfine}`\n",
        os = context.platform.os,
        architecture = context.platform.architecture,
        family = context.platform.family,
        logical_cpus = context.platform.logical_cpus,
        warmups = context.sampling.warmup_runs,
        minimum = context.sampling.minimum_runs,
        output_mode = context.sampling.output_mode,
        hyperfine = markdown_cell(hyperfine_version),
    );

    for (key, value) in &context.host {
        markdown.push_str(&format!(
            "- {}: `{}`\n",
            title_case(key),
            markdown_cell(value)
        ));
    }

    markdown.push_str("\n## Commands\n\n| Tool | Version | Command |\n|---|---|---|\n");
    for tool in &context.tools {
        markdown.push_str(&format!(
            "| {} | `{}` | `{}` |\n",
            tool.name,
            markdown_cell(&tool.version),
            markdown_cell(&tool.command)
        ));
    }

    if !context.skipped.is_empty() {
        markdown.push_str("\n## Skipped tools\n\n");
        for skipped in &context.skipped {
            markdown.push_str(&format!(
                "- **{}**: {}\n",
                skipped.name,
                markdown_cell(&skipped.reason)
            ));
        }
    }

    markdown.push_str("\n## Results\n\n");
    markdown.push_str(results.trim());
    markdown.push('\n');

    markdown.push_str("\n## Budget verdict\n\n");
    for (outcome, line) in verdict_lines(&measurements.verdict) {
        markdown.push_str(&format!("- **{}** {}\n", outcome.label(), line));
    }

    markdown.push_str(
        "\n## Summary\n\n\
         | Tool | Median (ms) | Mean ± σ (ms) | Min (ms) | Max (ms) | Median peak RSS (MiB) |\n\
         |---|---:|---:|---:|---:|---:|\n",
    );
    for tool in &measurements.tools {
        let rss = tool
            .peak_rss_median_bytes
            .map(|bytes| format!("{:.1}", mebibytes(bytes)))
            .unwrap_or_else(|| "n/a".into());
        markdown.push_str(&format!(
            "| {} | {:.1} | {:.1} ± {:.1} | {:.1} | {:.1} | {rss} |\n",
            markdown_cell(&tool.name),
            tool.median_ms,
            tool.mean_ms,
            tool.stddev_ms,
            tool.min_ms,
            tool.max_ms
        ));
    }
    markdown.push_str(&format!(
        "\npurr release binary: {} bytes ({:.2} MiB)\n",
        measurements.purr_binary_bytes,
        mebibytes(measurements.purr_binary_bytes)
    ));

    markdown.push_str(&format!(
        "\n## Cold span timings\n\n\
         {} cold runs of purr built with `--features profile`; spans overlap because probes run \
         in parallel.\n\n\
         | Span | Median (ms) | p95 (ms) | Samples |\n|---|---|---|---|\n",
        measurements.trace_runs
    ));
    if let Some(reason) = &measurements.span_error {
        markdown.push_str(&format!("| _skipped: {}_ | | | |\n", markdown_cell(reason)));
    }
    for span in &measurements.spans {
        markdown.push_str(&format!(
            "| {} | {:.2} | {:.2} | {} |\n",
            markdown_cell(&span.span),
            span.median_ms,
            span.p95_ms,
            span.samples
        ));
    }
    markdown
}

fn mebibytes(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn markdown_cell(value: &str) -> String {
    value
        .replace('|', "\\|")
        .replace('`', "\\`")
        .replace(['\r', '\n'], " ")
}

fn title_case(value: &str) -> String {
    if value == "cpu" {
        return "CPU".into();
    }

    let mut characters = value.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        budget::evaluate_budget,
        fixtures::{context, measurements, summary},
        spans::TRACE_RUNS,
    };

    #[test]
    fn renders_reproducibility_context_in_markdown() {
        let markdown = render_markdown(
            "| Command | Mean |\n|---|---|",
            "hyperfine 1.20.0",
            &context(),
            &measurements(),
        );

        assert!(markdown.contains("process completion"));
        assert!(
            markdown.contains("- **PASS** HARD: purr median 12.0 ms vs fastfetch median 20.0 ms")
        );
        assert!(markdown.contains("- **INFO** purr is 50x faster than neowofetch (600.0 ms)"));
        assert!(markdown.contains("6793656 bytes (6.48 MiB)"));
        assert!(markdown.contains("| purr | 12.0 | 12.5 ± 1.0 | 11.0 | 14.0 | 8.0 |"));
        assert!(markdown.contains("| fastfetch | 20.0 | 20.5 ± 1.0 | 19.0 | 22.0 | n/a |"));
        assert!(markdown.contains("| probe: GPU | 4.50 | 6.25 | 20 |"));
        assert!(markdown.contains("5 warmups"));
        assert!(markdown.contains("Test CPU"));
        assert!(markdown.contains("target/release/purr --no-config"));
        assert!(markdown.contains("**neofetch**: executable not found"));
        assert!(markdown.contains("| Command | Mean |"));
    }

    #[test]
    fn renders_unavailable_competitors_and_skipped_spans() {
        let tools = vec![summary("purr", 30.0)];
        let measurements = Measurements {
            purr_binary_bytes: 1,
            verdict: evaluate_budget(&tools).unwrap(),
            tools,
            trace_runs: TRACE_RUNS,
            spans: Vec::new(),
            span_error: Some("traced cargo build failed".into()),
        };

        let markdown = render_markdown("", "hyperfine 2.0.0", &context(), &measurements);

        assert!(markdown.contains("- **SKIPPED** HARD: purr vs fastfetch (fastfetch unavailable)"));
        assert!(markdown.contains("- **WARN** SOFT: purr median 30.0 ms <= 25 ms"));
        assert!(markdown.contains("- **SKIPPED** neofetch/neowofetch unavailable"));
        assert!(markdown.contains("| _skipped: traced cargo build failed_ | | | |"));
    }

    #[test]
    fn escapes_markdown_table_content() {
        assert_eq!(markdown_cell("one|two\nthree`"), "one\\|two three\\`");
    }

    #[test]
    fn enriches_hyperfine_json_without_replacing_results() {
        let mut document = serde_json::json!({
            "results": [{"command": "purr", "mean": 0.02}]
        });

        inject_json_context(
            &mut document,
            "hyperfine 1.20.0",
            &context(),
            &measurements(),
        )
        .unwrap();

        assert_eq!(document["bench_schema_version"], 2);
        assert_eq!(
            document["measurements"]["verdict"]["beats_fastfetch"],
            "pass"
        );
        assert_eq!(document["measurements"]["spans"][0]["span"], "probe: GPU");
        assert_eq!(document["hyperfine_version"], "hyperfine 1.20.0");
        assert_eq!(document["context"]["sampling"]["warmup_runs"], 5);
        assert_eq!(document["results"][0]["command"], "purr");
    }
}
