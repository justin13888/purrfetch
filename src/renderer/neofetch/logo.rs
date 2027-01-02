//! The ASCII logo beside the info block.

use crate::{
    ascii::{colors, get_ascii_art, get_distro_color},
    config::{Backend, NeofetchRendererConfig},
    term::Color,
};

/// A distro's logo under the configured overrides.
pub(super) struct Logo {
    lines: &'static [&'static str],
    /// Columns every row takes up, including rows past the logo's end.
    pub(super) width: usize,
    /// The colours of the art's `${c1}`..`${c6}` markers.
    pub(super) palette: [u8; 6],
    /// The distro's tint, which art without markers is drawn in.
    pub(super) tint: Color,
    bold: bool,
}

impl Logo {
    pub(super) fn new(distro: &str, config: &NeofetchRendererConfig) -> Self {
        let (mut lines, mut width, mut palette) = get_ascii_art(distro);
        // `backend = off` (neofetch --off) drops the logo entirely.
        if config.backend == Backend::Off {
            (lines, width) = (&[], 0);
        }
        // `ascii_colors` overrides the logo palette (padded with the logo's own).
        for (slot, &color) in palette.iter_mut().zip(&config.ascii.colors) {
            *slot = color;
        }
        Self {
            lines,
            width,
            palette,
            tint: get_distro_color(distro),
            bold: config.ascii.bold,
        }
    }

    pub(super) fn height(&self) -> usize {
        self.lines.len()
    }

    /// Row `index` with its colour markers expanded, or stripped without
    /// `color`. Rows past the end are blank but just as wide.
    pub(super) fn row(&self, index: usize, color: bool) -> String {
        match self.lines.get(index) {
            Some(line) if color => colors::expand(line, &self.palette, self.bold),
            Some(line) => colors::strip(line),
            None => " ".repeat(self.width),
        }
    }
}
