//! Installed-package counts per package manager.

/// macOS package counts mirroring neofetch: MacPorts then Homebrew (Cellar),
/// labelled "port"/"brew"; cargo and other language managers are not counted. libmacchina would count
/// both, and mislabels brew.
#[cfg(target_os = "macos")]
pub(super) fn counts() -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    if let Ok(out) = super::command::run_command("port", &["installed"]) {
        let n = parse_port_count(&out);
        if n > 0 {
            counts.push(("port".to_string(), n));
        }
    }
    let brew = count_cellar_formulae();
    if brew > 0 {
        counts.push(("brew".to_string(), brew));
    }
    counts
}

#[cfg(not(target_os = "macos"))]
pub(super) fn counts() -> Vec<(String, usize)> {
    use crate::readout::traits::PackageReadout as _;

    super::package_readout()
        .count_pkgs()
        .into_iter()
        .map(|(name, count)| (name.to_string(), count))
        .collect()
}

/// Count Homebrew formulae as the number of (non-hidden) directories under the
/// Cellar, matching neofetch's `dir "$(brew --cellar)"/*` (casks excluded).
#[cfg(target_os = "macos")]
fn count_cellar_formulae() -> usize {
    let cellars: Vec<String> = match super::command::run_command("brew", &["--cellar"]) {
        Ok(path) => vec![path],
        Err(_) => vec![
            "/opt/homebrew/Cellar".to_string(),
            "/usr/local/Cellar".to_string(),
        ],
    };
    cellars
        .iter()
        .filter_map(|p| std::fs::read_dir(p).ok())
        .flat_map(|rd| rd.flatten())
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .count()
}

/// Per-manager package count for `port installed` output, matching neofetch's
/// `${#pkgs[@]}` (every non-empty line, including the header line).
#[cfg(any(target_os = "macos", test))]
fn parse_port_count(output: &str) -> usize {
    output.lines().filter(|l| !l.trim().is_empty()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_count_includes_every_line() {
        // neofetch's per-manager count is the array length (header included).
        let out = "The following ports are currently installed:\n  pkg-a @1\n  pkg-b @2\n";
        assert_eq!(parse_port_count(out), 3);
    }
}
