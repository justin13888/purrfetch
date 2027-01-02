//! The report as printed beside an ASCII logo, one section per method.

use std::io::{self, Write};

use tracing::debug;
use unicode_width::UnicodeWidthStr;

use super::{
    clip::ClipWriter,
    colors::{ResolvedColors, resolve_colors},
    logo::Logo,
};
use crate::{
    config::NeofetchRendererConfig,
    term::{self, Color},
};

/// Blank columns between the logo and the info block.
const GAP: &str = "   ";

/// Writes the report top to bottom, each row starting with its row of the logo.
pub(super) struct Page<'a, W> {
    w: ClipWriter<W>,
    config: &'a NeofetchRendererConfig,
    logo: Logo,
    colors: ResolvedColors,
    /// Whether colour is allowed: off under the NO_COLOR convention, which
    /// `--stdout` sets.
    color: bool,
    /// The next row to print.
    row: usize,
}

impl<'a, W: Write> Page<'a, W> {
    pub(super) fn new(w: ClipWriter<W>, config: &'a NeofetchRendererConfig, logo: Logo) -> Self {
        Self {
            w,
            config,
            colors: resolve_colors(&config.colors, &logo.palette, logo.tint),
            logo,
            color: std::env::var_os("NO_COLOR").is_none(),
            row: 0,
        }
    }

    /// Write `text` in `color`, optionally bold, then reset. ANSI is zero-width
    /// so this never affects the renderer's column math.
    fn put(&mut self, color: Color, bold: bool, text: &str) -> io::Result<()> {
        if !self.color {
            return self.w.write_all(text.as_bytes());
        }
        let bold = if bold { term::BOLD } else { "" };
        write!(self.w, "{bold}{color}{text}{}", term::RESET)
    }

    /// Start the next row with its part of the logo.
    fn put_logo(&mut self) -> io::Result<()> {
        let art = self.logo.row(self.row, self.color);
        self.row += 1;
        self.put(self.logo.tint, false, &art)
    }

    /// Start the next row up to where its value goes.
    fn put_label(&mut self, label: &str) -> io::Result<()> {
        let config = self.config;
        self.put_logo()?;
        write!(self.w, "{GAP}")?;
        self.put(self.colors.subtitle, config.bold, label)?;
        self.put(self.colors.colon, config.bold, &config.separator)?;
        write!(self.w, " ")
    }

    /// 0-based column where a value starts. Labels are not padded (neofetch
    /// puts the colon right after the label), so it depends on the label.
    fn value_column(&self, label: &str) -> usize {
        self.logo.width + GAP.len() + label.width() + self.config.separator.width() + 1
    }

    /// The `username@hostname` title and the underline below it.
    pub(super) fn heading(&mut self, identity: Option<(String, String)>) -> io::Result<()> {
        let config = self.config;
        let mut title_len = 0;
        if let Some((username, hostname)) = identity {
            title_len = username.chars().count() + hostname.chars().count() + 1;
            self.put_logo()?;
            write!(self.w, "{GAP}")?;
            self.put(self.colors.title, config.bold, &username)?;
            self.put(self.colors.at, config.bold, "@")?;
            self.put(self.colors.title, config.bold, &hostname)?;
            writeln!(self.w)?;
        }
        if config.underline {
            self.put_logo()?;
            write!(self.w, "{GAP}")?;
            let underline = config.underline_char.repeat(title_len);
            self.put(self.colors.underline, false, &underline)?;
            writeln!(self.w)?;
        }
        Ok(())
    }

    /// One row per value, leaving out labels without any.
    pub(super) fn values(&mut self, labels: &[&str], values: &[Vec<String>]) -> io::Result<()> {
        for (label, values) in labels.iter().zip(values) {
            if values.is_empty() {
                debug!("Error while probing {}", label);
            }
            // Repeat the label on every line (e.g. one "GPU:" per GPU),
            // matching neofetch rather than leaving orphaned values.
            for value in values {
                self.put_label(label)?;
                self.put(self.colors.info, false, value)?;
                writeln!(self.w)?;
            }
        }
        Ok(())
    }

    /// Like [`Self::values`], but shows every label at once and fills each
    /// value in when it arrives. `gather` runs the probes: it calls its
    /// argument with each probe's index and values, and returns them all.
    pub(super) fn values_progressively(
        &mut self,
        labels: &[&str],
        gather: impl FnOnce(&mut dyn FnMut(usize, &[String])) -> Vec<Vec<String>>,
    ) -> io::Result<()> {
        let first_row = self.row;
        for label in labels {
            self.put_label(label)?;
            writeln!(self.w)?;
        }
        // The saved position is the row below the last label.
        write!(self.w, "{}", term::SAVE_CURSOR)?;
        self.w.flush()?;

        let values = gather(&mut |index, values| {
            if let [value] = values {
                // A failed write resurfaces when the rest of the page is written.
                let _ = self.fill_in(labels.len() - index, labels[index], value);
            }
        });

        let restore = term::RESTORE_CURSOR;
        if values.iter().all(|v| v.len() == 1) {
            return write!(self.w, "{restore}");
        }
        // Missing or multiple values change the number of rows: start over.
        let (rows, clear) = (labels.len(), term::CLEAR_DOWN);
        write!(self.w, "{restore}\x1b[{rows}A\x1b[1G{clear}")?;
        self.row = first_row;
        self.values(labels, &values)?;
        self.w.flush()
    }

    /// Write `value` after its label, `lines_up` rows above the saved position.
    fn fill_in(&mut self, lines_up: usize, label: &str, value: &str) -> io::Result<()> {
        let restore = term::RESTORE_CURSOR;
        let column = self.value_column(label);
        // Up to the probe's row, then to its 1-based column.
        write!(self.w, "{restore}\x1b[{lines_up}A\x1b[{}G", column + 1)?;
        self.w.set_column(column);
        self.put(self.colors.info, false, value)?;
        write!(self.w, "{restore}")?;
        self.w.set_column(0);
        self.w.flush()
    }

    /// The palette blocks, which mean nothing without colour.
    pub(super) fn color_blocks(&mut self) -> io::Result<()> {
        if !self.config.col || !self.color {
            return Ok(());
        }
        let blocks = &self.config.color_blocks;
        let offset = " ".repeat(blocks.offset.unwrap_or(3) as usize);
        let block = " ".repeat(blocks.width.max(1) as usize);
        let [start, end] = blocks.range;

        // Spacer line between probes and color blocks
        self.put_logo()?;
        writeln!(self.w)?;

        // Standard colours (0-7) then bright/extended colours (8+), each
        // group spanning `height` rows. The [0,15] default reproduces the
        // classic two rows of eight.
        for group in [start..=end.min(7), start.max(8)..=end] {
            if group.is_empty() {
                continue;
            }
            for _ in 0..blocks.height.max(1) {
                self.put_logo()?;
                write!(self.w, "{offset}")?;
                for c in group.clone() {
                    write!(self.w, "\x1b[48;5;{c}m{block}{}", term::RESET)?;
                }
                writeln!(self.w)?;
            }
        }
        Ok(())
    }

    /// The rows of the logo that reach below the info block.
    pub(super) fn finish(mut self) -> io::Result<()> {
        while self.row < self.logo.height() {
            self.put_logo()?;
            writeln!(self.w)?;
        }
        self.w.flush()
    }
}
