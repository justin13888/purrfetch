//! Counting rpm packages: from the SQLite database, or by asking `rpm`.

use std::path::{Path, PathBuf};

use tracing::{debug, info, warn};

use super::count_command_lines;
use crate::linux::sqlite;

/// Where rpm keeps its database: `/var/lib/rpm` traditionally, and
/// `/usr/lib/sysimage/rpm` on newer distributions (often with the former
/// as a symlink to it).
const RPM_DB_DIRS: [&str; 2] = ["/var/lib/rpm", "/usr/lib/sysimage/rpm"];

/// Installed rpm packages, from the system's rpm database directories and
/// the `rpm` on `PATH`.
pub(super) fn count_rpm() -> Option<usize> {
    count_rpm_in(&RPM_DB_DIRS.map(Path::new), "rpm").count
}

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

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::linux::testing::TempDir;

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
}
