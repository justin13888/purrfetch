//! Processes, from `/proc`: names, parents, and the terminal purr runs in.

use std::{fs, path::Path};

/// Shells skipped when walking up from purr to the terminal it runs in.
const COMMON_SHELLS: [&str; 10] = [
    "sh", "su", "nu", "bash", "fish", "dash", "tcsh", "zsh", "ksh", "csh",
];

/// Bound on that walk, so a process tree made only of shells (or a `/proc`
/// that stops answering) cannot loop.
const MAX_TERMINAL_HOPS: usize = 64;

/// The terminal purr runs in: starting from the parent of `parent` (purr's
/// parent is normally the shell), the first ancestor whose name is not a
/// common shell. Stops at the last readable ancestor.
pub(super) fn terminal_name(proc_root: &Path, parent: u32) -> Option<String> {
    let mut pid = parent_pid(proc_root, parent)?;
    let mut name = comm(proc_root, pid)?;
    for _ in 0..MAX_TERMINAL_HOPS {
        if !COMMON_SHELLS.contains(&name.as_str()) {
            break;
        }
        let Some(next) = parent_pid(proc_root, pid).filter(|&p| p != 0) else {
            break;
        };
        pid = next;
        match comm(proc_root, pid) {
            Some(next_name) => name = next_name,
            None => break,
        }
    }
    Some(name)
}

/// The `PPid` of `pid`, from `<proc_root>/<pid>/status`.
fn parent_pid(proc_root: &Path, pid: u32) -> Option<u32> {
    let status = fs::read_to_string(proc_root.join(pid.to_string()).join("status")).ok()?;
    status
        .lines()
        .find_map(|l| l.strip_prefix("PPid:"))
        .and_then(|v| v.trim().parse().ok())
}

pub(super) fn comm(proc_root: &Path, pid: u32) -> Option<String> {
    let comm = fs::read_to_string(proc_root.join(pid.to_string()).join("comm")).ok()?;
    Some(comm.trim_end_matches('\n').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linux::testing::TempDir;

    #[test]
    fn terminal_skips_shells_above_the_parent() {
        let proc = TempDir::new();
        proc.process(1, 0, "systemd");
        proc.process(10, 1, "kitty");
        proc.process(11, 10, "zsh");
        proc.process(12, 11, "bash");
        proc.process(13, 12, "mise");
        assert_eq!(terminal_name(&proc.0, 13).as_deref(), Some("kitty"));
        // purr's parent's parent is already the terminal.
        assert_eq!(terminal_name(&proc.0, 11).as_deref(), Some("kitty"));
    }

    #[test]
    fn terminal_stops_at_the_last_readable_ancestor() {
        let proc = TempDir::new();
        proc.process(20, 99, "bash");
        proc.process(21, 20, "zsh");
        assert_eq!(terminal_name(&proc.0, 21).as_deref(), Some("bash"));
        assert_eq!(terminal_name(&proc.0, 404), None);
    }

    #[test]
    fn terminal_walk_is_bounded() {
        let proc = TempDir::new();
        proc.process(30, 30, "sh");
        assert_eq!(terminal_name(&proc.0, 30).as_deref(), Some("sh"));
    }
}
