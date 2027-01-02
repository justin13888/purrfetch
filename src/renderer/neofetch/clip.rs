//! Clipping of rows to the terminal's width.

use std::io::Write;

use unicode_width::UnicodeWidthChar;

/// Position within an ANSI escape sequence, tracked across writes.
#[derive(Clone, Copy, PartialEq)]
enum Escape {
    None,
    /// Just after `ESC`.
    Start,
    /// Inside `ESC [ …`, up to its final byte.
    Csi,
}

/// Drops text past the terminal's last column, so a row never wraps and the
/// renderer's one-screen-row-per-line cursor math holds at any width. Escape
/// sequences are zero-width and always pass, keeping colours balanced. Without
/// a width, everything passes through untouched.
pub(super) struct ClipWriter<W> {
    inner: W,
    width: Option<usize>,
    column: usize,
    /// Set once a character was dropped: nothing more fits on this row, even
    /// if a narrower character would.
    clipped: bool,
    escape: Escape,
}

impl<W: Write> ClipWriter<W> {
    pub(super) fn new(inner: W, width: Option<usize>) -> Self {
        Self {
            inner,
            width,
            column: 0,
            clipped: false,
            escape: Escape::None,
        }
    }

    /// Record that the cursor was moved to 0-based `column`. Cursor commands
    /// pass through uninterpreted, so callers report where they land.
    pub(super) fn set_column(&mut self, column: usize) {
        self.column = column;
        self.clipped = false;
    }

    /// The underlying writer, for output that is not text.
    pub(super) fn unclipped(&mut self) -> &mut W {
        &mut self.inner
    }

    /// Whether `c` is written, advancing the row state past it.
    fn admit(&mut self, c: char, width: usize) -> bool {
        match (self.escape, c) {
            (_, '\x1b') => self.escape = Escape::Start,
            (Escape::Start, '[') => self.escape = Escape::Csi,
            (Escape::Start, _) | (Escape::Csi, '\x40'..='\x7e') => self.escape = Escape::None,
            (Escape::Csi, _) => {}
            (Escape::None, '\n' | '\r') => self.set_column(0),
            (Escape::None, _) => {
                let cells = match c {
                    '\t' => 8 - self.column % 8,
                    // Emoji presentation can widen the preceding character.
                    '\u{fe0f}' => 1,
                    _ => c.width().unwrap_or(0),
                };
                self.clipped |= self.column + cells > width;
                if self.clipped {
                    return false;
                }
                self.column += cells;
            }
        }
        true
    }
}

impl<W: Write> Write for ClipWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let Some(width) = self.width else {
            return self.inner.write(buf);
        };
        // Callers write whole strings, so this only fails on non-text output.
        let text = std::str::from_utf8(buf)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let kept: String = text.chars().filter(|&c| self.admit(c, width)).collect();
        self.inner.write_all(kept.as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `parts`, written one by one through a `ClipWriter` of `width` columns.
    fn clip(width: Option<usize>, parts: &[&str]) -> String {
        let mut out = Vec::new();
        let mut w = ClipWriter::new(&mut out, width);
        for part in parts {
            w.write_all(part.as_bytes()).unwrap();
        }
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn clip_cuts_each_row_at_the_width() {
        assert_eq!(clip(Some(4), &["abcd\nabcdef\nab"]), "abcd\nabcd\nab");
        // The column carries over between writes.
        assert_eq!(clip(Some(4), &["abc", "def", "\n", "ghijk"]), "abcd\nghij");
        assert_eq!(clip(Some(10), &["a\tbcd"]), "a\tbc");
    }

    #[test]
    fn clip_keeps_escape_sequences() {
        // Zero-width, and kept after the cut so colours are still reset.
        assert_eq!(
            clip(Some(3), &["\x1b[38;5;12mabcdef\x1b[0m\n"]),
            "\x1b[38;5;12mabc\x1b[0m\n"
        );
        // A sequence split across writes is still one sequence.
        assert_eq!(
            clip(Some(2), &["\x1b[", "38;5;12", "m", "abc", "\x1b7"]),
            "\x1b[38;5;12mab\x1b7"
        );
    }

    #[test]
    fn clip_measures_wide_and_combining_characters() {
        assert_eq!(clip(Some(4), &["日本語"]), "日本");
        // A wide character never straddles the edge, and ends the row.
        assert_eq!(clip(Some(3), &["日本a"]), "日");
        // A combining mark stays with its base, or is dropped with it.
        assert_eq!(clip(Some(1), &["e\u{301}e\u{301}"]), "e\u{301}");
        assert_eq!(clip(Some(1), &["\u{2764}\u{fe0f}"]), "\u{2764}");
    }

    #[test]
    fn clip_honours_cursor_moves() {
        let mut out = Vec::new();
        let mut w = ClipWriter::new(&mut out, Some(4));
        w.write_all(b"abcdef").unwrap();
        w.set_column(2);
        w.write_all(b"XYZ").unwrap();
        w.set_column(9);
        w.write_all(b"gone").unwrap();
        assert_eq!(out, b"abcdXY");
    }

    #[test]
    fn unknown_width_passes_everything_through() {
        let text = "\x1b[1m日本語\t\x1b[0m long row\n";
        assert_eq!(clip(None, &[text]), text);
    }
}
