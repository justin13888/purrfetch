//! Installed-package counts per package manager.

mod rpm;

use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use tracing::{debug, debug_span, warn};

use super::sqlite;
use super::traits::{self, PackageManager};
use rpm::count_rpm;

pub struct PackageReadout;

impl traits::PackageReadout for PackageReadout {
    fn new() -> Self {
        PackageReadout
    }

    fn count_pkgs(&self) -> Vec<(PackageManager, usize)> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let counters: [(PackageManager, &dyn Fn() -> Option<usize>); 12] = [
            (PackageManager::Pacman, &count_pacman),
            (PackageManager::Dpkg, &count_dpkg),
            (PackageManager::Rpm, &count_rpm),
            (PackageManager::Portage, &count_portage),
            (PackageManager::Cargo, &|| count_cargo(home.as_deref())),
            (PackageManager::Xbps, &|| {
                count_command_lines("xbps-query", &["-l"])
            }),
            (PackageManager::Eopkg, &|| {
                count_entries(Path::new("/var/lib/eopkg/package"), |_| true)
            }),
            (PackageManager::Apk, &count_apk),
            (PackageManager::Flatpak, &|| count_flatpak(home.as_deref())),
            (PackageManager::Snap, &|| {
                count_entries(Path::new("/var/lib/snapd/snaps"), |name| {
                    Path::new(name).extension() == Some(OsStr::new("snap"))
                })
            }),
            (PackageManager::Homebrew, &|| {
                count_homebrew(home.as_deref())
            }),
            (PackageManager::Nix, &count_nix),
        ];
        counters
            .into_iter()
            .filter_map(|(manager, count)| {
                let _span = debug_span!("pkg_manager", %manager).entered();
                count().map(|n| (manager, n))
            })
            .collect()
    }
}

/// Entries of `dir` whose file name passes `keep`, or `None` when `dir`
/// cannot be read.
fn count_entries(dir: &Path, keep: impl Fn(&OsStr) -> bool) -> Option<usize> {
    let entries = fs::read_dir(dir).ok()?;
    Some(
        entries
            .map_while(Result::ok)
            .filter(|e| keep(&e.file_name()))
            .count(),
    )
}

/// Entries two levels below `dir` (`dir/*/*`), descending only into real
/// directories, not symlinks.
fn count_depth_two(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .map_while(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| fs::read_dir(e.path()).map_or(0, |d| d.map_while(Result::ok).count()))
        .sum()
}

/// One package per directory in pacman's local database, less its
/// `ALPM_DB_VERSION` file.
fn count_pacman() -> Option<usize> {
    count_entries(Path::new("/var/lib/pacman/local"), |_| true).map(|n| n.saturating_sub(1))
}

/// One `<package>.list` file per installed dpkg package.
fn count_dpkg() -> Option<usize> {
    count_entries(Path::new("/var/lib/dpkg/info"), |name| {
        Path::new(name).extension() == Some(OsStr::new("list"))
    })
}

/// Portage's `/var/db/pkg/<category>/<package>`.
fn count_portage() -> Option<usize> {
    let dir = Path::new("/var/db/pkg");
    dir.exists().then(|| count_depth_two(dir))
}

/// Binaries installed by `cargo install` in `$CARGO_HOME/bin`
/// (default `~/.cargo/bin`); none counts as no cargo.
fn count_cargo(home: Option<&Path>) -> Option<usize> {
    let cargo_home = match std::env::var_os("CARGO_HOME").filter(|v| !v.is_empty()) {
        Some(dir) => std::env::current_dir().ok()?.join(dir),
        None => home?.join(".cargo"),
    };
    count_entries(&cargo_home.join("bin"), |_| true).filter(|&n| n > 0)
}

/// Alpine's installed database holds one blank-line-terminated stanza per
/// package; `apk info` is the fallback when it cannot be read.
fn count_apk() -> Option<usize> {
    match fs::read_to_string("/lib/apk/db/installed") {
        Ok(content) => Some(content.lines().filter(|l| l.is_empty()).count()),
        Err(_) => count_command_lines("apk", &["info"]),
    }
}

/// Flatpak apps and runtimes, system-wide and per user, counted per
/// installed branch (`<kind>/<id>/<arch>/<branch>`). `.Locale` and `.Debug`
/// extensions are not counted.
fn count_flatpak(home: Option<&Path>) -> Option<usize> {
    let mut installs = vec![PathBuf::from("/var/lib/flatpak")];
    installs.extend(home.map(|h| h.join(".local/share/flatpak")));
    let mut total = 0;
    for install in installs {
        for kind in ["app", "runtime"] {
            let Ok(ids) = fs::read_dir(install.join(kind)) else {
                continue;
            };
            for id in ids.map_while(Result::ok) {
                let name = id.file_name();
                let name = name.to_string_lossy();
                if name.contains(".Locale") || name.contains(".Debug") {
                    continue;
                }
                total += count_depth_two(&id.path());
            }
        }
    }
    (total > 0).then_some(total)
}

/// Formulae in Linuxbrew's Cellar, per user or the shared prefix.
fn count_homebrew(home: Option<&Path>) -> Option<usize> {
    let base = home
        .map(|h| h.join(".linuxbrew"))
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from("/home/linuxbrew/.linuxbrew"));
    if !base.is_dir() {
        return None;
    }
    count_entries(&base.join("Cellar"), |name| name != ".keepme")
}

/// Valid, signed store paths in the Nix database. The store database is
/// read as immutable, as Nix's own tools treat it: a pending write-ahead log
/// is not consulted.
fn count_nix() -> Option<usize> {
    let path = Path::new("/nix/var/nix/db/db.sqlite");
    if !path.is_file() {
        return None;
    }
    let count = sqlite::Database::open(path)
        .and_then(|db| db.count_non_null(&db.table("ValidPaths")?, "sigs"));
    match count {
        Ok(n) => {
            debug!(path = %path.display(), count = n, "nix: counted signed store paths");
            usize::try_from(n).ok()
        }
        Err(error) => {
            warn!(path = %path.display(), %error, "nix: could not read the store database");
            None
        }
    }
}

/// Run `program` with fixed `args` and count the lines it prints, or `None`
/// when it is missing, fails, or prints nothing.
fn count_command_lines(program: &str, args: &[&str]) -> Option<usize> {
    let _span = debug_span!("subprocess", cmd = %program).entered();
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    count_lines(&String::from_utf8_lossy(&output.stdout))
}

/// Non-blank lines in `output`, or `None` when there are none.
fn count_lines(output: &str) -> Option<usize> {
    let n = output.lines().filter(|l| !l.trim().is_empty()).count();
    (n > 0).then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linux::testing::TempDir;

    #[test]
    fn counts_entries_and_nested_entries() {
        let root = TempDir::new();
        for (category, packages) in [("app-misc", 2), ("sys-apps", 3)] {
            for p in 0..packages {
                fs::create_dir_all(root.0.join(category).join(format!("p{p}"))).unwrap();
            }
        }
        fs::write(root.0.join("loose-file"), b"").unwrap();
        assert_eq!(count_depth_two(&root.0), 5);
        assert_eq!(count_entries(&root.0, |_| true), Some(3));
        assert_eq!(count_entries(&root.0, |n| n == "loose-file"), Some(1));
        assert_eq!(count_entries(&root.0.join("missing"), |_| true), None);
    }

    #[test]
    fn counts_flatpak_branches_without_locale_and_debug() {
        let home = TempDir::new();
        let install = home.0.join(".local/share/flatpak");
        for id in [
            "org.example.App",
            "org.example.App.Locale",
            "org.example.App.Debug",
        ] {
            fs::create_dir_all(install.join("app").join(id).join("x86_64/stable")).unwrap();
        }
        fs::create_dir_all(install.join("runtime/org.example.Platform/x86_64/24.08")).unwrap();
        fs::create_dir_all(install.join("runtime/org.example.Platform/x86_64/23.08")).unwrap();
        let system = count_flatpak(None).unwrap_or(0);
        assert_eq!(count_flatpak(Some(&home.0)), Some(system + 3));
    }

    #[test]
    fn counts_non_blank_lines() {
        assert_eq!(count_lines("a\nb\n\nc\n"), Some(3));
        assert_eq!(count_lines("\n  \n"), None);
        assert_eq!(count_lines(""), None);
    }
}
