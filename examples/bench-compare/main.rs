//! Portable end-to-end comparison benchmark for purr and other fetch tools.

mod budget;
mod context;
mod files;
#[cfg(test)]
mod fixtures;
mod hyperfine;
mod process;
mod report;
mod spans;
mod tools;

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

use crossterm::style::Stylize;

use budget::{evaluate_budget, print_verdict};
use context::BenchmarkContext;
use files::{read_json, relative_path, remove_if_present};
use hyperfine::{
    MINIMUM_RUNS, WARMUP_RUNS, hyperfine_summaries, required_hyperfine_version, run_hyperfine,
};
use report::{Measurements, enrich_json, enrich_markdown};
use spans::{SpanTiming, TRACE_RUNS, build_traced_purr, measure_spans};
use tools::{ToolSpec, available_tools, competitor_specs, preflight_tool};

fn main() {
    if let Err(error) = run() {
        eprintln!("{}", format!("Error: {error}").red());
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    validate_arguments()?;

    let repository_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    env::set_current_dir(&repository_root)
        .map_err(|error| format!("could not enter the repository root: {error}"))?;

    let scratch_directory = repository_root.join("target/bench-compare");
    fs::create_dir_all(&scratch_directory)
        .map_err(|error| format!("could not create benchmark scratch directory: {error}"))?;

    let macchina_config = scratch_directory.join("macchina.toml");
    fs::write(&macchina_config, "")
        .map_err(|error| format!("could not create the macchina configuration: {error}"))?;

    let temporary_json = scratch_directory.join("hyperfine.json");
    let temporary_markdown = scratch_directory.join("hyperfine.md");
    remove_if_present(&temporary_json)?;
    remove_if_present(&temporary_markdown)?;

    let result = execute_benchmark(
        &repository_root,
        &macchina_config,
        &temporary_json,
        &temporary_markdown,
    );

    let cleanup_result = [&macchina_config, &temporary_json, &temporary_markdown]
        .into_iter()
        .try_for_each(|path| remove_if_present(path));

    match (result, cleanup_result) {
        (Err(error), _) => Err(error),
        (Ok(()), Err(error)) => Err(error),
        (Ok(()), Ok(())) => Ok(()),
    }
}

fn validate_arguments() -> Result<(), String> {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    match arguments.as_slice() {
        [] => Ok(()),
        [argument] if argument == "--help" || argument == "-h" => {
            println!(
                "Usage: cargo run --release --example bench-compare\n\n\
                 Builds purr and benchmarks every available supported fetch tool."
            );
            std::process::exit(0);
        }
        _ => Err(format!(
            "unexpected arguments: {}\nUsage: cargo run --release --example bench-compare",
            arguments.join(" ")
        )),
    }
}

fn execute_benchmark(
    repository_root: &Path,
    macchina_config: &Path,
    temporary_json: &Path,
    temporary_markdown: &Path,
) -> Result<(), String> {
    let hyperfine_version = required_hyperfine_version()?;

    build_purr()?;
    let purr_executable = purr_executable(env::consts::EXE_SUFFIX);
    let purr_spec = ToolSpec {
        name: "purr",
        executables: vec![purr_executable.clone()],
        arguments: vec!["--no-config".into(), "--stdout".into()],
        version_arguments: &["--version"],
    };
    let purr = preflight_tool(&purr_spec)
        .map_err(|reason| format!("the freshly built purr executable is unusable: {reason}"))?;

    let macchina_config = relative_path(repository_root, macchina_config)?;
    let (competitors, skipped) = available_tools(&competitor_specs(&macchina_config));
    let tools: Vec<_> = std::iter::once(purr).chain(competitors).collect();

    println!(
        "\nBenchmarking {} with {WARMUP_RUNS} warmups and at least {MINIMUM_RUNS} measured runs.",
        tools
            .iter()
            .map(|tool| tool.name)
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!("Each command's complete stdout is drained through a pipe.\n");

    run_hyperfine(&tools, temporary_json, temporary_markdown)?;

    let hyperfine_results = read_json(temporary_json)?;
    let summaries = hyperfine_summaries(&hyperfine_results);
    let verdict = evaluate_budget(&summaries)?;

    let (spans, span_error) = match trace_purr(repository_root, &tools[0].arguments) {
        Ok(spans) => (spans, None),
        Err(reason) => {
            let warning = format!("Warning: skipping span timings: {reason}");
            eprintln!("{}", warning.yellow());
            (Vec::new(), Some(reason))
        }
    };

    let purr_binary_bytes = fs::metadata(&purr_executable)
        .map_err(|error| format!("could not stat {purr_executable}: {error}"))?
        .len();
    let measurements = Measurements {
        purr_binary_bytes,
        tools: summaries,
        trace_runs: TRACE_RUNS,
        spans,
        span_error,
        verdict,
    };
    print_verdict(&measurements.verdict);

    let context = BenchmarkContext::new(&purr_executable, tools, skipped);
    let json_output = repository_root.join("bench-results.json");
    let markdown_output = repository_root.join("bench-results.md");
    enrich_json(
        hyperfine_results,
        &json_output,
        &hyperfine_version,
        &context,
        &measurements,
    )?;
    enrich_markdown(
        temporary_markdown,
        &markdown_output,
        &hyperfine_version,
        &context,
        &measurements,
    )?;

    println!(
        "\nResults saved to {} and {}.",
        json_output.display(),
        markdown_output.display()
    );
    Ok(())
}

fn build_purr() -> Result<(), String> {
    println!("Building purr (release, locked)...");
    let build_status = Command::new("cargo")
        .args(["build", "--release", "--locked", "--bin", "purr"])
        .status()
        .map_err(|error| format!("could not start cargo: {error}"))?;
    if !build_status.success() {
        return Err(format!("cargo build failed with {build_status}"));
    }
    Ok(())
}

/// Span timings of a separate build, so tracing never slows the timed binary.
fn trace_purr(repository_root: &Path, arguments: &[String]) -> Result<Vec<SpanTiming>, String> {
    println!("\nBuilding traced purr (release, profile feature)...");
    let traced_purr = build_traced_purr(repository_root)?;
    println!("Collecting cold span timings over {TRACE_RUNS} runs...");
    let traces = repository_root.join("target/bench-compare/traces");
    measure_spans(&traced_purr, arguments, &traces)
}

fn purr_executable(executable_suffix: &str) -> String {
    format!("target/release/purr{executable_suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructs_platform_specific_purr_path() {
        assert_eq!(purr_executable(""), "target/release/purr");
        assert_eq!(purr_executable(".exe"), "target/release/purr.exe");
    }
}
