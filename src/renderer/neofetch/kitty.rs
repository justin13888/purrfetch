//! The report beside an image, for terminals with the Kitty graphics protocol.

use std::io::Write;

use super::{NeofetchRenderer, clip::ClipWriter};
use crate::{
    config::Backend,
    renderer::{RendererError, image},
    term,
};

impl NeofetchRenderer {
    /// If the Kitty image backend applies, render the image with the info block
    /// beside it and return `true`; otherwise return `false` to fall back to
    /// ASCII. Falls back whenever the terminal isn't Kitty or the source isn't
    /// a readable PNG, so non-Kitty terminals are unaffected.
    pub(super) fn draw_image(&self) -> Result<bool, RendererError> {
        if self.config.backend != Backend::Kitty {
            return Ok(false);
        }
        let Some(src) = self.config.image_source.clone() else {
            return Ok(false);
        };
        if !image::kitty_supported() {
            return Ok(false);
        }
        let Ok(png) = std::fs::read(&src) else {
            return Ok(false);
        };
        let Some((iw, ih)) = image::png_dimensions(&png) else {
            return Ok(false);
        };

        let cols = self.config.image_cols.max(1) as u32;
        // Terminal cells are ~2x taller than wide, so halve the row estimate.
        let rows = ((cols as f64 * ih as f64 / iw as f64) / 2.0)
            .round()
            .max(1.0) as u32;
        let pad = " ".repeat(cols as usize + 2);

        let lines = self.build_info_lines()?;

        let mut w = ClipWriter::new(
            std::io::BufWriter::new(std::io::stdout().lock()),
            term::width(),
        );
        // Print the info block left-padded to clear the image area, then draw the
        // image over that margin from the saved top-left position.
        write!(w, "{}", term::SAVE_CURSOR)?;
        for line in &lines {
            write!(w, "{pad}{line}\r\n")?;
        }
        write!(w, "{}", term::RESTORE_CURSOR)?;
        // The image payload isn't text, so it bypasses clipping.
        image::display_png(w.unclipped(), &png, cols, rows)?;
        let total = lines.len().max(rows as usize);
        write!(w, "{}\x1b[{total}E", term::RESTORE_CURSOR)?;
        w.flush()?;
        Ok(true)
    }

    /// Build the plain info lines (title, underline, probe values) for the image
    /// backend, where the image rather than ASCII art occupies the left column.
    fn build_info_lines(&self) -> Result<Vec<String>, RendererError> {
        let values = self.gather(&mut |_, _| {});
        let sep = &self.config.separator;
        let mut lines = Vec::new();
        if self.config.title {
            let (username, hostname) = self.title_identity()?;
            let title = format!("{username}@{hostname}");
            let len = title.chars().count();
            lines.push(title);
            if self.config.underline {
                lines.push(self.config.underline_char.repeat(len));
            }
        }
        for (probe, values) in self.config.probes.iter().zip(&values) {
            for value in values {
                lines.push(format!("{}{sep} {value}", probe.label()));
            }
        }
        Ok(lines)
    }
}
