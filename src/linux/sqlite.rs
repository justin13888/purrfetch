//! A read-only reader for just enough of the SQLite file format
//! (<https://www.sqlite.org/fileformat2.html>) to count the rows of a table
//! in a package database, without linking or loading an SQLite library.
//!
//! It reads the main database file only. Changes still held in a
//! write-ahead log (`<db>-wal`) are invisible to it, so a caller that needs
//! current data must check the log itself (see [`wal_is_empty`]). Anything it
//! does not understand (a `WITHOUT ROWID` table, a non-UTF-8 schema, a
//! malformed page) is an error rather than a guess.

use std::{
    fmt,
    fs::File,
    io,
    os::unix::fs::FileExt,
    path::{Path, PathBuf},
};

const MAGIC: &[u8; 16] = b"SQLite format 3\0";
const HEADER_LEN: usize = 100;
const PAGE_LEAF_TABLE: u8 = 0x0D;
const PAGE_INTERIOR_TABLE: u8 = 0x05;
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

    fn read_page(&self, page_no: u32) -> Result<Vec<u8>> {
        let mut page = vec![0u8; self.page_size as usize];
        self.file
            .read_exact_at(&mut page, self.page_offset(page_no)?)?;
        Ok(page)
    }

    fn page_offset(&self, page_no: u32) -> Result<u64> {
        if page_no == 0 || page_no > self.page_count {
            return Err(Error::Corrupt("page number out of range"));
        }
        Ok(u64::from(page_no - 1) * u64::from(self.page_size))
    }

    /// Visit every leaf page of the table b-tree rooted at `root`, read in
    /// full.
    fn walk_leaves(
        &self,
        root: u32,
        mut visit: impl FnMut(&[u8], u32) -> Result<()>,
    ) -> Result<()> {
        self.walk(root, true, |page_no, node| match node {
            Node::Leaf(page) => visit(page, page_no),
            _ => Ok(()),
        })
    }

    /// Depth-first walk of the table b-tree rooted at `root`. Leaf pages are
    /// passed whole when `full_leaves`, otherwise only their cell count.
    /// Every page is visited at most once, so a corrupt pointer cycle ends
    /// the walk with an error instead of looping.
    fn walk(
        &self,
        root: u32,
        full_leaves: bool,
        mut visit: impl FnMut(u32, Node<'_>) -> Result<()>,
    ) -> Result<()> {
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![root];
        while let Some(page_no) = stack.pop() {
            if !seen.insert(page_no) {
                return Err(Error::Corrupt("b-tree page reached twice"));
            }
            let header_at = if page_no == 1 { HEADER_LEN } else { 0 };
            let offset = self.page_offset(page_no)?;
            let mut head = [0u8; 12];
            self.file
                .read_exact_at(&mut head, offset + header_at as u64)?;
            match head[0] {
                PAGE_LEAF_TABLE if !full_leaves => {
                    visit(page_no, Node::LeafHeader(be_u16(&head[3..5])))?;
                }
                PAGE_LEAF_TABLE => {
                    let page = self.read_page(page_no)?;
                    visit(page_no, Node::Leaf(&page))?;
                }
                PAGE_INTERIOR_TABLE => {
                    let page = self.read_page(page_no)?;
                    let cells = usize::from(be_u16(&head[3..5]));
                    let pointers = header_at + 12;
                    for i in 0..cells {
                        let cell = cell_offset(&page, pointers, i)?;
                        let child = page
                            .get(cell..cell + 4)
                            .ok_or(Error::Corrupt("interior cell out of bounds"))?;
                        stack.push(be_u32(child));
                    }
                    stack.push(be_u32(&head[8..12]));
                    visit(page_no, Node::Interior)?;
                }
                0x02 | 0x0A => return Err(Error::Unsupported("table is not a rowid table")),
                _ => return Err(Error::Corrupt("unknown b-tree page type")),
            }
        }
        Ok(())
    }

    /// The byte offset of each cell on a table leaf page.
    fn leaf_cells(&self, page: &[u8], page_no: u32) -> Result<Vec<usize>> {
        let header_at = if page_no == 1 { HEADER_LEN } else { 0 };
        let cells = usize::from(be_u16(
            page.get(header_at + 3..header_at + 5)
                .ok_or(Error::Corrupt("short page"))?,
        ));
        (0..cells)
            .map(|i| cell_offset(page, header_at + 8, i))
            .collect()
    }

    /// The part of a leaf cell's payload stored on the page itself.
    fn local_payload<'p>(&self, page: &'p [u8], cell: usize) -> Result<LocalPayload<'p>> {
        let (payload_len, a) = varint(page.get(cell..).unwrap_or_default())?;
        let (_rowid, b) = varint(page.get(cell + a..).unwrap_or_default())?;
        let start = cell + a + b;
        let usable = u64::from(self.usable_size);
        let max_local = usable - 35;
        let local_len = if payload_len <= max_local {
            payload_len
        } else {
            let min_local = (usable - 12) * 32 / 255 - 23;
            let k = min_local + (payload_len - min_local) % (usable - 4);
            if k <= max_local { k } else { min_local }
        };
        let end = start + local_len as usize;
        let bytes = page
            .get(start..end)
            .ok_or(Error::Corrupt("cell payload out of bounds"))?;
        let overflow = if local_len < payload_len {
            let pointer = page
                .get(end..end + 4)
                .ok_or(Error::Corrupt("overflow pointer out of bounds"))?;
            Some(be_u32(pointer))
        } else {
            None
        };
        Ok(LocalPayload {
            bytes,
            total_len: payload_len,
            overflow,
        })
    }

    /// A leaf cell's whole payload, following its overflow chain.
    fn full_payload(&self, page: &[u8], cell: usize, limit: u64) -> Result<Vec<u8>> {
        let local = self.local_payload(page, cell)?;
        if local.total_len > limit {
            return Err(Error::Corrupt("payload larger than expected"));
        }
        let total = local.total_len as usize;
        let mut payload = Vec::with_capacity(total);
        payload.extend_from_slice(local.bytes);
        let mut next = local.overflow;
        let mut seen = std::collections::HashSet::new();
        while payload.len() < total {
            let page_no = next.ok_or(Error::Corrupt("overflow chain ends early"))?;
            if !seen.insert(page_no) {
                return Err(Error::Corrupt("overflow chain loops"));
            }
            let page = self.read_page(page_no)?;
            let content = &page[4..self.usable_size as usize];
            let take = content.len().min(total - payload.len());
            payload.extend_from_slice(&content[..take]);
            next = Some(be_u32(&page[..4])).filter(|&n| n != 0);
        }
        Ok(payload)
    }
}

enum Node<'p> {
    LeafHeader(u16),
    Leaf(&'p [u8]),
    Interior,
}

struct LocalPayload<'p> {
    bytes: &'p [u8],
    total_len: u64,
    overflow: Option<u32>,
}

/// A decoded record: its serial types and the byte range of each value.
struct Record<'r> {
    body: &'r [u8],
    columns: Vec<(u64, std::ops::Range<usize>)>,
}

impl<'r> Record<'r> {
    fn parse(payload: &'r [u8]) -> Result<Self> {
        let (header_len, mut at) = varint(payload)?;
        let header_len =
            usize::try_from(header_len).map_err(|_| Error::Corrupt("record header too long"))?;
        if header_len > payload.len() {
            return Err(Error::Corrupt("record header out of bounds"));
        }
        let mut columns = Vec::new();
        let mut body_at = header_len;
        while at < header_len {
            let (serial, n) = varint(&payload[at..header_len])?;
            at += n;
            let len = serial_len(serial)?;
            columns.push((serial, body_at..body_at + len));
            body_at += len;
        }
        if body_at > payload.len() {
            return Err(Error::Corrupt("record body out of bounds"));
        }
        Ok(Self {
            body: payload,
            columns,
        })
    }

    /// The serial type of column `index` from the record header at the start
    /// of `payload`, which need hold only the header. A column the record
    /// predates (added later by `ALTER TABLE ADD COLUMN`) is NULL, type 0.
    fn serial_type(payload: &[u8], index: usize) -> Result<u64> {
        let (header_len, mut at) = varint(payload)?;
        let header_len =
            usize::try_from(header_len).map_err(|_| Error::Corrupt("record header too long"))?;
        if header_len > payload.len() {
            return Err(Error::Unsupported(
                "record header spills to an overflow page",
            ));
        }
        let mut column = 0;
        while at < header_len {
            let (serial, n) = varint(&payload[at..header_len])?;
            if column == index {
                return Ok(serial);
            }
            at += n;
            column += 1;
        }
        Ok(0)
    }

    fn text(&self, index: usize) -> Result<Option<&'r str>> {
        match self.columns.get(index) {
            None | Some((0, _)) => Ok(None),
            Some((serial, range)) if *serial >= 13 && serial % 2 == 1 => {
                std::str::from_utf8(&self.body[range.clone()])
                    .map(Some)
                    .map_err(|_| Error::Corrupt("text is not UTF-8"))
            }
            Some(_) => Err(Error::Corrupt("expected a text column")),
        }
    }

    fn int(&self, index: usize) -> Result<Option<i64>> {
        let Some((serial, range)) = self.columns.get(index) else {
            return Ok(None);
        };
        let bytes = &self.body[range.clone()];
        match serial {
            0 => Ok(None),
            1..=6 => {
                // Big-endian two's complement, sign-extended from its width.
                let mut value = if bytes[0] & 0x80 != 0 { -1i64 } else { 0 };
                for &byte in bytes {
                    value = (value << 8) | i64::from(byte);
                }
                Ok(Some(value))
            }
            8 => Ok(Some(0)),
            9 => Ok(Some(1)),
            _ => Err(Error::Corrupt("expected an integer column")),
        }
    }
}

/// The byte length of a value with this serial type.
fn serial_len(serial: u64) -> Result<usize> {
    Ok(match serial {
        0 | 8 | 9 => 0,
        1 => 1,
        2 => 2,
        3 => 3,
        4 => 4,
        5 => 6,
        6 | 7 => 8,
        10 | 11 => return Err(Error::Corrupt("reserved serial type")),
        n => usize::try_from((n - 12) / 2).map_err(|_| Error::Corrupt("value too long"))?,
    })
}

/// Decode an SQLite varint: big-endian, 7 bits per byte with the high bit
/// set on all but the last, and all 8 bits of a ninth byte. Returns the
/// value and the bytes consumed.
fn varint(bytes: &[u8]) -> Result<(u64, usize)> {
    let mut value = 0u64;
    for (i, &byte) in bytes.iter().take(9).enumerate() {
        if i == 8 {
            return Ok(((value << 8) | u64::from(byte), 9));
        }
        value = (value << 7) | u64::from(byte & 0x7F);
        if byte & 0x80 == 0 {
            return Ok((value, i + 1));
        }
    }
    Err(Error::Corrupt("truncated varint"))
}

/// The offset of cell `i`, from the cell pointer array at `pointers`.
fn cell_offset(page: &[u8], pointers: usize, i: usize) -> Result<usize> {
    let at = pointers + 2 * i;
    let pointer = page
        .get(at..at + 2)
        .ok_or(Error::Corrupt("cell pointer out of bounds"))?;
    let offset = usize::from(be_u16(pointer));
    if offset >= page.len() {
        return Err(Error::Corrupt("cell out of bounds"));
    }
    Ok(offset)
}

fn be_u16(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[0], bytes[1]])
}

fn be_u32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// The position of `column` in a `CREATE TABLE` statement's column list,
/// matched case-insensitively. Table constraints after the columns are not
/// columns and end the search.
fn column_index(create_sql: &str, column: &str) -> Option<usize> {
    let open = create_sql.find('(')?;
    let close = create_sql.rfind(')')?;
    let body = create_sql.get(open + 1..close)?;

    let mut definitions = Vec::new();
    let (mut depth, mut quote, mut start) = (0usize, None::<char>, 0usize);
    for (i, c) in body.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"' | '`') => quote = Some(c),
            (None, '[') => quote = Some(']'),
            (None, '(') => depth += 1,
            (None, ')') => depth = depth.saturating_sub(1),
            (None, ',') if depth == 0 => {
                definitions.push(&body[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    definitions.push(&body[start..]);

    for (index, definition) in definitions.iter().enumerate() {
        let name = definition.trim_start();
        let first = name
            .split(|c: char| c.is_whitespace() || c == '(')
            .next()
            .unwrap_or_default();
        if ["CONSTRAINT", "PRIMARY", "UNIQUE", "CHECK", "FOREIGN"]
            .iter()
            .any(|k| first.eq_ignore_ascii_case(k))
        {
            return None;
        }
        if unquote(name).eq_ignore_ascii_case(column) {
            return Some(index);
        }
    }
    None
}

/// The leading identifier of a column definition, without its quotes.
fn unquote(definition: &str) -> &str {
    let mut chars = definition.chars();
    let close = match chars.next() {
        Some('"') => '"',
        Some('\'') => '\'',
        Some('`') => '`',
        Some('[') => ']',
        _ => {
            return definition
                .split(|c: char| c.is_whitespace() || c == '(')
                .next()
                .unwrap_or_default();
        }
    };
    let rest = &definition[1..];
    rest.find(close).map_or(rest, |end| &rest[..end])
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

    #[test]
    fn decodes_varints() {
        assert_eq!(varint(&[0x05]).unwrap(), (5, 1));
        assert_eq!(varint(&[0x81, 0x00]).unwrap(), (128, 2));
        assert_eq!(varint(&[0xFF; 9]).unwrap(), (u64::MAX, 9));
        assert!(varint(&[0x81]).is_err());
    }

    #[test]
    fn finds_columns_in_create_statements() {
        let sql = "CREATE TABLE ValidPaths (id integer primary key, \"path\" text, \
                   [hash] text check (length(hash) > 0), `sigs` text, ca text, \
                   foreign key (id) references x(id))";
        assert_eq!(column_index(sql, "id"), Some(0));
        assert_eq!(column_index(sql, "path"), Some(1));
        assert_eq!(column_index(sql, "HASH"), Some(2));
        assert_eq!(column_index(sql, "sigs"), Some(3));
        assert_eq!(column_index(sql, "ca"), Some(4));
        assert_eq!(column_index(sql, "foreign"), None);
        assert_eq!(column_index(sql, "references"), None);
    }
}
