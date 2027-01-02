//! Running programs and reading what they print.

use std::{
    io,
    process::{Command, Output, Stdio},
};

pub(super) fn run_captured(executable: &str, arguments: &[String]) -> io::Result<Output> {
    Command::new(executable)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
}

pub(super) fn capture_version(executable: &str, arguments: &[&str]) -> Option<String> {
    let output = Command::new(executable)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .ok()?;

    first_nonempty_line(&output.stdout)
        .or_else(|| first_nonempty_line(&output.stderr))
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn first_nonempty_line(bytes: &[u8]) -> Option<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(ToOwned::to_owned)
}

pub(super) fn output_detail(output: &Output) -> String {
    first_nonempty_line(&output.stderr)
        .or_else(|| first_nonempty_line(&output.stdout))
        .map(|line| format!(": {line}"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_the_first_nonempty_version_line() {
        assert_eq!(
            first_nonempty_line(b"\n\nhyperfine 1.20.0\nmore"),
            Some("hyperfine 1.20.0".into())
        );
        assert_eq!(first_nonempty_line(b"\n"), None);
    }
}
