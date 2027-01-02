//! The fetch tools under comparison, and whether each one runs here.

use std::io;

use crossterm::style::Stylize;

use super::context::SkippedTool;
use super::process::{capture_version, output_detail, run_captured};

const FASTFETCH_STRUCTURE: &str = "Title:Separator:OS:Host:Kernel:Uptime:Packages:Shell:Display:DE:WM:WMTheme:Theme:Icons:\
     Terminal:TerminalFont:CPU:GPU:Memory";

#[derive(Debug)]
pub(super) struct ToolSpec {
    pub(super) name: &'static str,
    pub(super) executables: Vec<String>,
    pub(super) arguments: Vec<String>,
    pub(super) version_arguments: &'static [&'static str],
}

#[derive(Debug)]
pub(super) struct AvailableTool {
    pub(super) name: &'static str,
    pub(super) version: String,
    pub(super) arguments: Vec<String>,
    pub(super) command: String,
}

pub(super) fn competitor_specs(macchina_config: &str) -> Vec<ToolSpec> {
    vec![
        ToolSpec {
            name: "fastfetch",
            executables: vec!["fastfetch".into()],
            arguments: vec![
                "--config".into(),
                "none".into(),
                "--pipe".into(),
                "--structure".into(),
                FASTFETCH_STRUCTURE.into(),
            ],
            version_arguments: &["--version"],
        },
        ToolSpec {
            name: "macchina",
            executables: vec!["macchina".into()],
            arguments: vec!["--config".into(), macchina_config.into()],
            version_arguments: &["--version"],
        },
        ToolSpec {
            name: "neofetch",
            executables: vec!["neofetch".into()],
            arguments: vec!["--config".into(), "none".into()],
            version_arguments: &["--version"],
        },
        ToolSpec {
            name: "neowofetch",
            executables: vec!["neowofetch".into()],
            arguments: vec!["--config".into(), "none".into()],
            version_arguments: &["--version"],
        },
        ToolSpec {
            name: "screenfetch",
            executables: vec!["screenfetch".into(), "screenfetch-dev".into()],
            arguments: Vec::new(),
            version_arguments: &["--version"],
        },
        ToolSpec {
            name: "nerdfetch",
            executables: vec!["nerdfetch".into()],
            arguments: Vec::new(),
            version_arguments: &["-v"],
        },
    ]
}

/// Sort `specs` into the tools that run here and those that do not.
pub(super) fn available_tools(specs: &[ToolSpec]) -> (Vec<AvailableTool>, Vec<SkippedTool>) {
    let mut available = Vec::new();
    let mut skipped = Vec::new();
    for spec in specs {
        match preflight_tool(spec) {
            Ok(tool) => available.push(tool),
            Err(reason) => {
                let warning = format!("Warning: skipping {}: {reason}", spec.name);
                eprintln!("{}", warning.yellow());
                skipped.push(SkippedTool {
                    name: spec.name,
                    reason,
                });
            }
        }
    }
    (available, skipped)
}

pub(super) fn preflight_tool(spec: &ToolSpec) -> Result<AvailableTool, String> {
    let mut failures = Vec::new();
    let mut found_executable = false;

    for executable in &spec.executables {
        let executable = executable.as_str();
        let output = match run_captured(executable, &spec.arguments) {
            Ok(output) => {
                found_executable = true;
                output
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => {
                found_executable = true;
                failures.push(format!("{executable} could not start: {error}"));
                continue;
            }
        };

        if !output.status.success() {
            failures.push(format!(
                "{executable} preflight exited with {}{}",
                output.status,
                output_detail(&output)
            ));
            continue;
        }

        let version =
            capture_version(executable, spec.version_arguments).unwrap_or_else(|| "unknown".into());
        return Ok(AvailableTool {
            name: spec.name,
            version,
            arguments: spec.arguments.clone(),
            command: command_line(executable, &spec.arguments),
        });
    }

    if found_executable {
        Err(failures.join("; "))
    } else {
        Err(format!(
            "executable not found (tried {})",
            spec.executables.join(", ")
        ))
    }
}

fn command_line(executable: &str, arguments: &[String]) -> String {
    std::iter::once(executable)
        .chain(arguments.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ")
}
