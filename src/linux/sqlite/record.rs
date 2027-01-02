//! Decoding of records: varints, serial types, and column values.

use super::{Error, Result};

/// A decoded record: its serial types and the byte range of each value.
pub(super) struct Record<'r> {
    body: &'r [u8],
    columns: Vec<(u64, std::ops::Range<usize>)>,
}

impl<'r> Record<'r> {
    pub(super) fn parse(payload: &'r [u8]) -> Result<Self> {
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
    pub(super) fn serial_type(payload: &[u8], index: usize) -> Result<u64> {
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

    pub(super) fn text(&self, index: usize) -> Result<Option<&'r str>> {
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

    pub(super) fn int(&self, index: usize) -> Result<Option<i64>> {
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
pub(super) fn varint(bytes: &[u8]) -> Result<(u64, usize)> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_varints() {
        assert_eq!(varint(&[0x05]).unwrap(), (5, 1));
        assert_eq!(varint(&[0x81, 0x00]).unwrap(), (128, 2));
        assert_eq!(varint(&[0xFF; 9]).unwrap(), (u64::MAX, 9));
        assert!(varint(&[0x81]).is_err());
    }
}
