//! A read-only reader for just enough of the SQLite file format
//! (<https://www.sqlite.org/fileformat2.html>) to count the rows of a table
//! in a package database, without linking or loading an SQLite library.
//!
//! It reads the main database file only. Changes still held in a
//! write-ahead log (`<db>-wal`) are invisible to it, so a caller that needs
//! current data must check the log itself (see [`wal_is_empty`]). Anything it
//! does not understand (a `WITHOUT ROWID` table, a non-UTF-8 schema, a
//! malformed page) is an error rather than a guess.

mod btree;
mod record;
mod schema;

use std::{
    fmt,
    fs::File,
    io,
    os::unix::fs::FileExt as _,
    path::{Path, PathBuf},
};

use btree::{Node, be_u32};
use record::Record;
use schema::column_index;

const MAGIC: &[u8; 16] = b"SQLite format 3\0";

const HEADER_LEN: usize = 100;

/// Upper bound on a schema row's payload, so a corrupt length cannot make
/// the reader allocate without limit.
const MAX_SCHEMA_PAYLOAD: u64 = 1 << 20;

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// The file is not a database this reader understands.
    Unsupported(&'static str),
    /// The file contradicts the format.
    Corrupt(&'static str),
    NoSuchTable(String),
    NoSuchColumn(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "I/O error: {e}"),
            Error::Unsupported(what) => write!(f, "unsupported database: {what}"),
            Error::Corrupt(what) => write!(f, "malformed database: {what}"),
            Error::NoSuchTable(t) => write!(f, "no table named {t}"),
            Error::NoSuchColumn(c) => write!(f, "no column named {c}"),
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// A table found in the schema.
#[derive(Debug)]
pub struct Table {
    root_page: u32,
    sql: String,
}

/// An open database file.
pub struct Database {
    file: File,
    page_size: u32,
    usable_size: u32,
    page_count: u32,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path)?;
        let mut header = [0u8; HEADER_LEN];
        file.read_exact_at(&mut header, 0)
            .map_err(|_| Error::Unsupported("shorter than a database header"))?;
        if &header[..16] != MAGIC {
            return Err(Error::Unsupported("not an SQLite 3 database"));
        }
        let page_size = match u16::from_be_bytes([header[16], header[17]]) {
            1 => 65536,
            n => u32::from(n),
        };
        if !page_size.is_power_of_two() || !(512..=65536).contains(&page_size) {
            return Err(Error::Corrupt("invalid page size"));
        }
        let usable_size = page_size - u32::from(header[20]);
        if usable_size < 480 {
            return Err(Error::Corrupt("invalid reserved space"));
        }
        if be_u32(&header[56..60]) != 1 {
            return Err(Error::Unsupported("text encoding is not UTF-8"));
        }
        let page_count = u32::try_from(file.metadata()?.len() / u64::from(page_size))
            .map_err(|_| Error::Corrupt("too many pages"))?;
        Ok(Self {
            file,
            page_size,
            usable_size,
            page_count,
        })
    }

    /// Find the rowid table named `name` (case-insensitively, as SQLite
    /// matches names) in the schema.
    pub fn table(&self, name: &str) -> Result<Table> {
        let mut found = None;
        self.walk_leaves(1, |page, page_no| {
            for cell in self.leaf_cells(page, page_no)? {
                let payload = self.full_payload(page, cell, MAX_SCHEMA_PAYLOAD)?;
                let row = Record::parse(&payload)?;
                if row.text(0)? == Some("table")
                    && row.text(1)?.is_some_and(|n| n.eq_ignore_ascii_case(name))
                {
                    let root_page = row
                        .int(3)?
                        .and_then(|n| u32::try_from(n).ok())
                        .filter(|&n| n >= 1)
                        .ok_or(Error::Corrupt("table without a root page"))?;
                    let sql = row.text(4)?.unwrap_or_default().to_string();
                    found = Some(Table { root_page, sql });
                }
            }
            Ok(())
        })?;
        found.ok_or_else(|| Error::NoSuchTable(name.to_string()))
    }

    /// The number of rows in `table`. Reads only the header of each leaf
    /// page, so the cost scales with the table's page count, not its size.
    pub fn count_rows(&self, table: &Table) -> Result<u64> {
        let mut rows = 0u64;
        self.walk(table.root_page, false, |_, node| {
            if let Node::LeafHeader(cells) = node {
                rows += u64::from(cells);
            }
            Ok(())
        })?;
        Ok(rows)
    }

    /// The number of rows in `table` whose `column` is not NULL, i.e.
    /// `SELECT COUNT(column) FROM table`.
    pub fn count_non_null(&self, table: &Table, column: &str) -> Result<u64> {
        let index = column_index(&table.sql, column)
            .ok_or_else(|| Error::NoSuchColumn(column.to_string()))?;
        let mut rows = 0u64;
        self.walk_leaves(table.root_page, |page, page_no| {
            for cell in self.leaf_cells(page, page_no)? {
                let local = self.local_payload(page, cell)?;
                if Record::serial_type(local.bytes, index)? != 0 {
                    rows += 1;
                }
            }
            Ok(())
        })?;
        Ok(rows)
    }
}

/// Whether the write-ahead log beside `db` is absent or empty, i.e. the main
/// file holds every committed change.
pub fn wal_is_empty(db: &Path) -> bool {
    let mut wal = PathBuf::from(db).into_os_string();
    wal.push("-wal");
    match std::fs::metadata(wal) {
        Ok(meta) => meta.len() == 0,
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    /// A database built by the real SQLite library, deleted on drop.
    struct Fixture(PathBuf);

    impl Fixture {
        fn new(page_size: u32, sql: &str) -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "purrfetch-sqlite-test-{}-{id}.sqlite",
                std::process::id()
            ));
            let _ = std::fs::remove_file(&path);
            let connection = sqlite::open(&path).unwrap();
            connection
                .execute(format!("PRAGMA page_size = {page_size}; {sql}"))
                .unwrap();
            drop(connection);
            Self(path)
        }

        fn open(&self) -> Database {
            Database::open(&self.0).unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            for suffix in ["-wal", "-shm", "-journal"] {
                let mut sidecar = self.0.clone().into_os_string();
                sidecar.push(suffix);
                let _ = std::fs::remove_file(sidecar);
            }
        }
    }

    /// `INSERT` statements for `rows` rows of `table`, each with a blob of
    /// `blob_len` bytes, in one transaction.
    fn inserts(table: &str, rows: usize, blob_len: usize) -> String {
        format!(
            "BEGIN; WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {rows}) \
             INSERT INTO {table} (blob) SELECT zeroblob({blob_len}) FROM n; COMMIT;"
        )
    }

    #[test]
    fn counts_rows_on_a_single_leaf() {
        let db = Fixture::new(
            4096,
            &format!(
                "CREATE TABLE Packages (hnum INTEGER PRIMARY KEY AUTOINCREMENT, blob BLOB NOT NULL); {}",
                inserts("Packages", 7, 16)
            ),
        );
        let db = db.open();
        let table = db.table("Packages").unwrap();
        assert_eq!(db.count_rows(&table).unwrap(), 7);
    }

    #[test]
    fn counts_rows_across_interior_pages_and_overflow() {
        // rpm-sized headers: most rows overflow, and thousands of them need
        // a b-tree several levels deep on 512-byte pages.
        for page_size in [512, 4096, 65536] {
            let db = Fixture::new(
                page_size,
                &format!(
                    "CREATE TABLE 'Packages' (hnum INTEGER PRIMARY KEY AUTOINCREMENT, blob BLOB NOT NULL); \
                     CREATE TABLE 'Installtid' (key 'INTEGER' NOT NULL, hnum INTEGER NOT NULL, idx INTEGER NOT NULL); \
                     {} INSERT INTO Installtid SELECT hnum, hnum, 0 FROM Packages;",
                    inserts("Packages", 2500, 3000)
                ),
            );
            let db = db.open();
            for name in ["Packages", "Installtid", "installtid"] {
                let table = db.table(name).unwrap();
                assert_eq!(
                    db.count_rows(&table).unwrap(),
                    2500,
                    "{name} at {page_size}"
                );
            }
        }
    }

    #[test]
    fn deleted_rows_are_not_counted() {
        let db = Fixture::new(
            1024,
            &format!(
                "CREATE TABLE t (id INTEGER PRIMARY KEY, blob BLOB); {} \
                 DELETE FROM t WHERE id % 3 = 0;",
                inserts("t", 900, 40)
            ),
        );
        let db = db.open();
        let table = db.table("t").unwrap();
        assert_eq!(db.count_rows(&table).unwrap(), 600);
    }

    #[test]
    fn finds_a_table_in_a_schema_spanning_pages() {
        let mut sql = String::new();
        for i in 0..300 {
            sql.push_str(&format!(
                "CREATE TABLE filler_{i} (a TEXT, b TEXT, c TEXT, d TEXT, e TEXT, \
                 f TEXT DEFAULT '{}');",
                "x".repeat(i)
            ));
        }
        sql.push_str("CREATE TABLE target (id INTEGER PRIMARY KEY, blob BLOB);");
        sql.push_str(&inserts("target", 42, 8));
        let db = Fixture::new(512, &sql);
        let db = db.open();
        let table = db.table("target").unwrap();
        assert_eq!(db.count_rows(&table).unwrap(), 42);
        assert!(matches!(db.table("missing"), Err(Error::NoSuchTable(_))));
    }

    #[test]
    fn counts_non_null_values_of_a_column() {
        // Nix's ValidPaths shape, with `sigs` NULL on every fourth row and a
        // column added after some rows were written.
        let db = Fixture::new(
            1024,
            "CREATE TABLE ValidPaths (id integer primary key autoincrement not null, \
               path text unique not null, hash text not null, registrationTime integer not null, \
               deriver text, narSize integer, ultimate integer, sigs text, ca text); \
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000) \
             INSERT INTO ValidPaths (path, hash, registrationTime, sigs) \
               SELECT '/nix/store/' || i, 'sha256:x', i, CASE WHEN i % 4 = 0 THEN NULL ELSE 'sig' END FROM n; \
             ALTER TABLE ValidPaths ADD COLUMN extra text; \
             INSERT INTO ValidPaths (path, hash, registrationTime, sigs, extra) VALUES ('/late', 'h', 1, 'sig', 'e');",
        );
        let db = db.open();
        let table = db.table("ValidPaths").unwrap();
        assert_eq!(db.count_non_null(&table, "sigs").unwrap(), 1501);
        assert_eq!(db.count_non_null(&table, "extra").unwrap(), 1);
        assert_eq!(db.count_rows(&table).unwrap(), 2001);
        assert!(matches!(
            db.count_non_null(&table, "nope"),
            Err(Error::NoSuchColumn(_))
        ));
    }

    #[test]
    fn rejects_without_rowid_tables() {
        let db = Fixture::new(
            4096,
            "CREATE TABLE w (k TEXT PRIMARY KEY, v TEXT) WITHOUT ROWID; INSERT INTO w VALUES ('a', 'b');",
        );
        let db = db.open();
        let table = db.table("w").unwrap();
        assert!(matches!(db.count_rows(&table), Err(Error::Unsupported(_))));
    }

    #[test]
    fn rejects_files_that_are_not_databases() {
        let path =
            std::env::temp_dir().join(format!("purrfetch-sqlite-test-{}-junk", std::process::id()));
        std::fs::write(&path, vec![b'x'; 4096]).unwrap();
        assert!(matches!(Database::open(&path), Err(Error::Unsupported(_))));
        std::fs::write(&path, b"short").unwrap();
        assert!(matches!(Database::open(&path), Err(Error::Unsupported(_))));
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(Database::open(&path), Err(Error::Io(_))));
    }

    #[test]
    fn truncated_files_are_corrupt_not_miscounted() {
        let db = Fixture::new(
            1024,
            &format!(
                "CREATE TABLE t (id INTEGER PRIMARY KEY, blob BLOB); {}",
                inserts("t", 500, 200)
            ),
        );
        let len = std::fs::metadata(&db.0).unwrap().len();
        let file = std::fs::OpenOptions::new().write(true).open(&db.0).unwrap();
        file.set_len(len / 2).unwrap();
        let db = db.open();
        let table = db.table("t").unwrap();
        assert!(matches!(db.count_rows(&table), Err(Error::Corrupt(_))));
    }

    #[test]
    fn wal_is_empty_only_when_absent_or_zero_length() {
        let db = Fixture::new(4096, "CREATE TABLE t (id INTEGER PRIMARY KEY);");
        assert!(wal_is_empty(&db.0));
        let mut wal = db.0.clone().into_os_string();
        wal.push("-wal");
        std::fs::write(&wal, b"").unwrap();
        assert!(wal_is_empty(&db.0));
        std::fs::write(&wal, b"frames").unwrap();
        assert!(!wal_is_empty(&db.0));
    }
}
