//! Installed-package counts per package manager.

use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use tracing::{debug, debug_span, info, warn};

use super::sqlite;
use super::traits::{self, PackageManager};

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

/// Where rpm keeps its database: `/var/lib/rpm` traditionally, and
/// `/usr/lib/sysimage/rpm` on newer distributions (often with the former
/// as a symlink to it).
const RPM_DB_DIRS: [&str; 2] = ["/var/lib/rpm", "/usr/lib/sysimage/rpm"];

/// How [`count_rpm`] arrived at its answer, for the log line that explains
/// it.
#[derive(Debug, PartialEq, Eq)]
enum RpmPlan {
    /// Count the `Installtid` index of this `rpmdb.sqlite` directly.
    Sqlite(PathBuf),
    /// Ask `rpm -qa`, for this reason.
    Command(String),
    /// No rpm database exists here.
    Absent,
}

/// Decide how to count rpm packages, from what exists under `dirs`.
///
/// Fedora and RHEL 9+ keep an SQLite `rpmdb.sqlite`, read directly. Older
/// and other layouts (Berkeley DB `Packages`, openSUSE's ndb
/// `Packages.db`), or an `rpmdb.sqlite` whose write-ahead log still holds
/// changes, are left to `rpm -qa`.
fn rpm_plan(dirs: &[&Path]) -> RpmPlan {
    let mut reasons = Vec::new();
    for dir in dirs {
        let db = dir.join("rpmdb.sqlite");
        if db.is_file() {
            if sqlite::wal_is_empty(&db) {
                return RpmPlan::Sqlite(db);
            }
            reasons.push(format!(
                "{} has uncheckpointed changes in its write-ahead log",
                db.display()
            ));
        }
    }
    if let Some(reason) = reasons.into_iter().next() {
        return RpmPlan::Command(reason);
    }
    match dirs.iter().find(|d| d.is_dir()) {
        Some(dir) => RpmPlan::Command(format!(
            "{} holds no rpmdb.sqlite (a Berkeley DB or ndb database)",
            dir.display()
        )),
        None => RpmPlan::Absent,
    }
}

/// Installed rpm packages, from the system's rpm database directories and
/// the `rpm` on `PATH`.
fn count_rpm() -> Option<usize> {
    count_rpm_in(&RPM_DB_DIRS.map(Path::new), "rpm").count
}

/// What [`count_rpm_in`] answered, and the source it logged as answering.
#[derive(Debug, PartialEq, Eq)]
struct RpmCount {
    count: Option<usize>,
    source: RpmSource,
}

/// Which source [`count_rpm_in`] used, as its log lines name it.
#[derive(Debug, PartialEq, Eq)]
enum RpmSource {
    /// No rpm database under the searched directories.
    Absent,
    /// The `rpmdb.sqlite` file was read directly.
    Sqlite,
    /// `rpm -qa` was run, for this logged reason.
    Command(String),
}

/// Count rpm packages from the databases under `dirs`, running `rpm` (with
/// the fixed arguments `-qa`) when they cannot be read directly. Logs which
/// source answered and why, so a wrong or missing count can be traced from
/// `RUST_LOG=purr_lib=debug` output.
fn count_rpm_in(dirs: &[&Path], rpm: &str) -> RpmCount {
    let reason = match rpm_plan(dirs) {
        RpmPlan::Absent => {
            debug!(?dirs, "rpm: no rpm database; not counting");
            return RpmCount {
                count: None,
                source: RpmSource::Absent,
            };
        }
        RpmPlan::Sqlite(db) => match count_rpmdb_sqlite(&db) {
            Ok(n) => {
                debug!(source = "sqlite", path = %db.display(), count = n, "rpm: counted packages");
                return RpmCount {
                    count: Some(n),
                    source: RpmSource::Sqlite,
                };
            }
            Err(error) => format!("reading {} failed: {error}", db.display()),
        },
        RpmPlan::Command(reason) => reason,
    };
    info!(source = "rpm -qa", %reason, "rpm: falling back to `rpm -qa`");
    let count = count_command_lines(rpm, &["-qa"]);
    match count {
        Some(n) => debug!(source = "rpm -qa", count = n, "rpm: counted packages"),
        None => warn!(
            source = "rpm -qa",
            "rpm: `rpm -qa` failed or listed nothing; leaving rpm out"
        ),
    }
    RpmCount {
        count,
        source: RpmSource::Command(reason),
    }
}

/// rpm writes one `Installtid` row per installed header, so its row count is
/// the number of packages `rpm -qa` lists.
fn count_rpmdb_sqlite(path: &Path) -> sqlite::Result<usize> {
    let db = sqlite::Database::open(path)?;
    let rows = db.count_rows(&db.table("Installtid")?)?;
    usize::try_from(rows).map_err(|_| sqlite::Error::Corrupt("row count overflows"))
}

/// Run `program` with fixed `args` and count the lines it prints, or `None`
/// when it is missing, fails, or prints nothing.
fn count_command_lines(program: &str, args: &[&str]) -> Option<usize> {
    // Look the program up first, as libmacchina did, so a host without it
    // (xbps-query and apk everywhere but Void and Alpine) pays no failed spawn.
    if !is_executable_on_path(program, std::env::var_os("PATH").as_deref()) {
        return None;
    }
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

/// Whether `program` resolves to an executable file: as given when it contains
/// a `/`, otherwise in one of the `path` directories, as `execvp` searches.
fn is_executable_on_path(program: &str, path: Option<&OsStr>) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let executable = |candidate: &Path| {
        fs::metadata(candidate).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return executable(Path::new(program));
    }
    path.is_some_and(|dirs| std::env::split_paths(dirs).any(|dir| executable(&dir.join(program))))
}

/// Non-blank lines in `output`, or `None` when there are none.
fn count_lines(output: &str) -> Option<usize> {
    let n = output.lines().filter(|l| !l.trim().is_empty()).count();
    (n > 0).then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("purrfetch-pkg-test-{}-{id}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// An `rpmdb.sqlite` in `dir` whose `Installtid` index lists `packages`.
    fn rpmdb(dir: &Path, packages: usize) {
        let db = ::sqlite::open(dir.join("rpmdb.sqlite")).unwrap();
        db.execute(format!(
            "CREATE TABLE 'Installtid' (key 'INTEGER' NOT NULL, hnum INTEGER NOT NULL, idx INTEGER NOT NULL); \
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {packages}) \
             INSERT INTO Installtid SELECT i, i, 0 FROM n;"
        ))
        .unwrap();
    }

    #[test]
    fn plans_sqlite_when_the_database_is_checkpointed() {
        let root = TempDir::new();
        let (var, sysimage) = (root.0.join("var"), root.0.join("sysimage"));
        fs::create_dir_all(&sysimage).unwrap();
        rpmdb(&sysimage, 3);
        let db = sysimage.join("rpmdb.sqlite");
        assert_eq!(rpm_plan(&[&var, &sysimage]), RpmPlan::Sqlite(db.clone()));
        assert_eq!(count_rpmdb_sqlite(&db).unwrap(), 3);

        let mut wal = db.clone().into_os_string();
        wal.push("-wal");
        fs::write(&wal, b"").unwrap();
        assert_eq!(rpm_plan(&[&var, &sysimage]), RpmPlan::Sqlite(db.clone()));
    }

    #[test]
    fn plans_the_command_when_the_wal_holds_changes() {
        let root = TempDir::new();
        rpmdb(&root.0, 3);
        let mut wal = root.0.join("rpmdb.sqlite").into_os_string();
        wal.push("-wal");
        fs::write(&wal, b"frames").unwrap();
        let RpmPlan::Command(reason) = rpm_plan(&[&root.0]) else {
            panic!("expected the rpm -qa fallback");
        };
        assert!(reason.contains("write-ahead log"), "{reason}");
    }

    #[test]
    fn plans_the_command_for_other_database_formats() {
        let root = TempDir::new();
        fs::write(root.0.join("Packages.db"), b"ndb").unwrap();
        let RpmPlan::Command(reason) = rpm_plan(&[&root.0.join("missing"), &root.0]) else {
            panic!("expected the rpm -qa fallback");
        };
        assert!(reason.contains("no rpmdb.sqlite"), "{reason}");
    }

    #[test]
    fn plans_nothing_without_an_rpm_database() {
        let root = TempDir::new();
        assert_eq!(rpm_plan(&[&root.0.join("missing")]), RpmPlan::Absent);
    }

    /// A program that cannot be run, standing in for a missing `rpm`.
    const NO_RPM: &str = "/nonexistent/purrfetch-test-rpm";

    #[test]
    fn counts_rpm_from_sqlite_without_running_rpm() {
        let root = TempDir::new();
        rpmdb(&root.0, 4);
        assert_eq!(
            count_rpm_in(&[&root.0], NO_RPM),
            RpmCount {
                count: Some(4),
                source: RpmSource::Sqlite,
            }
        );
    }

    #[test]
    fn falls_back_to_rpm_when_the_sqlite_read_fails() {
        let root = TempDir::new();
        let db = root.0.join("rpmdb.sqlite");
        fs::write(&db, b"not an SQLite database").unwrap();
        assert_eq!(rpm_plan(&[&root.0]), RpmPlan::Sqlite(db.clone()));

        // `echo -qa` prints its argument: one line, so one "package".
        let counted = count_rpm_in(&[&root.0], "echo");
        assert_eq!(counted.count, Some(1));
        let RpmSource::Command(reason) = counted.source else {
            panic!("expected the rpm -qa fallback, got {:?}", counted.source);
        };
        assert!(
            reason.starts_with(&format!("reading {} failed: ", db.display())),
            "{reason}"
        );

        // A fallback whose `rpm` cannot run leaves rpm out, still naming why.
        let missing = count_rpm_in(&[&root.0], NO_RPM);
        assert_eq!(missing.count, None);
        assert!(matches!(missing.source, RpmSource::Command(r) if r == reason));
    }

    #[test]
    fn counts_no_rpm_without_a_database() {
        let root = TempDir::new();
        assert_eq!(
            count_rpm_in(&[&root.0.join("missing")], "echo"),
            RpmCount {
                count: None,
                source: RpmSource::Absent,
            }
        );
    }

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
    fn finds_only_executable_files_on_path() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new();
        let tool = dir.0.join("tool");
        fs::write(&tool, b"#!/bin/sh\n").unwrap();
        let path = std::env::join_paths([Path::new("/nonexistent"), &dir.0]).unwrap();

        // Not executable yet: execvp would skip it, so this must too.
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!is_executable_on_path("tool", Some(&path)));

        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(is_executable_on_path("tool", Some(&path)));
        assert!(is_executable_on_path(tool.to_str().unwrap(), None));
        assert!(!is_executable_on_path("tool", None));
        assert!(!is_executable_on_path("missing", Some(&path)));
        // A directory with the program's name is not a match.
        fs::create_dir(dir.0.join("subdir")).unwrap();
        assert!(!is_executable_on_path("subdir", Some(&path)));
    }

    #[test]
    fn counts_non_blank_lines() {
        assert_eq!(count_lines("a\nb\n\nc\n"), Some(3));
        assert_eq!(count_lines("\n  \n"), None);
        assert_eq!(count_lines(""), None);
    }
}
