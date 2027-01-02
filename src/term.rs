//! The few ANSI escape sequences and terminal queries the renderers need.

use std::fmt;

/// Cursor and screen control, in the forms terminals have supported longest.
pub const SAVE_CURSOR: &str = "\x1b7";
pub const RESTORE_CURSOR: &str = "\x1b8";
pub const CLEAR_DOWN: &str = "\x1b[J";
pub const BOLD: &str = "\x1b[1m";
pub const RESET: &str = "\x1b[0m";

/// A foreground colour. Displays as the sequence that selects it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    /// The terminal's default foreground.
    Reset,
    /// A 256-colour palette index.
    AnsiValue(u8),
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Color::Reset => f.write_str("\x1b[39m"),
            Color::AnsiValue(c) => write!(f, "\x1b[38;5;{c}m"),
        }
    }
}

/// Terminal width in columns, or `None` when it can't be determined (some
/// pseudo-terminals report 0).
#[cfg(unix)]
pub fn width() -> Option<usize> {
    use std::os::fd::AsRawFd;

    let query = |fd| {
        // SAFETY: a zeroed `winsize` (plain integers) is a valid value.
        let mut size: libc::winsize = unsafe { std::mem::zeroed() };
        // SAFETY: TIOCGWINSZ writes one `winsize`, which `size` is valid for.
        let rc = unsafe { libc::ioctl(fd, libc::TIOCGWINSZ, &mut size) };
        (rc == 0 && size.ws_col > 0).then_some(size.ws_col.into())
    };
    match std::fs::File::open("/dev/tty") {
        Ok(tty) => query(tty.as_raw_fd()),
        Err(_) => query(libc::STDOUT_FILENO),
    }
}

#[cfg(windows)]
pub fn width() -> Option<usize> {
    let (cols, _) = crossterm::terminal::size().ok()?;
    (cols > 0).then_some(cols.into())
}

/// Make the console interpret escape sequences. Only Windows needs asking.
pub fn enable_ansi() {
    #[cfg(windows)]
    crossterm::ansi_support::supports_ansi();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::{Command, cursor, style, terminal};

    fn ansi(command: impl Command) -> String {
        let mut out = String::new();
        command.write_ansi(&mut out).unwrap();
        out
    }

    /// crossterm is the oracle: every sequence must match what it emits.
    #[test]
    fn sequences_match_crossterm() {
        assert_eq!(SAVE_CURSOR, ansi(cursor::SavePosition));
        assert_eq!(RESTORE_CURSOR, ansi(cursor::RestorePosition));
        assert_eq!(
            CLEAR_DOWN,
            ansi(terminal::Clear(terminal::ClearType::FromCursorDown))
        );
        assert_eq!(BOLD, ansi(style::SetAttribute(style::Attribute::Bold)));
        assert_eq!(RESET, ansi(style::SetAttribute(style::Attribute::Reset)));
        assert_eq!(RESET, ansi(style::ResetColor));

        // Otherwise crossterm omits colours when the tests run under NO_COLOR.
        style::force_color_output(true);
        assert_eq!(
            Color::Reset.to_string(),
            ansi(style::SetForegroundColor(style::Color::Reset))
        );
        for c in 0..=u8::MAX {
            assert_eq!(
                Color::AnsiValue(c).to_string(),
                ansi(style::SetForegroundColor(style::Color::AnsiValue(c)))
            );
        }
    }
}
