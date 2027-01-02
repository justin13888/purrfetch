//! Settings of the output renderers.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::ProbeConfig;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct NeofetchRendererConfig {
    /// Whether to display the title
    /// (e.g. "johndoe@myhostname\n------------------")
    pub title: bool,
    pub underline: bool,
    pub col: bool,

    /// Separator between a label and its value (neofetch `separator`).
    #[serde(default = "default_separator")]
    pub separator: String,
    /// Bold the title and labels (neofetch `bold`).
    #[serde(default = "default_bold")]
    pub bold: bool,
    /// Character used for the title underline (neofetch `underline_char`).
    #[serde(default = "default_underline_char")]
    pub underline_char: String,
    /// Show the fully-qualified hostname in the title (neofetch `title_fqdn`).
    #[serde(default)]
    pub title_fqdn: bool,
    /// 256-colour text slots `[title, @, underline, subtitle, colon, info]`
    /// (neofetch `colors`). Empty means use the distro's logo colour.
    #[serde(default)]
    pub colors: Vec<u8>,
    /// Color-block grid layout (neofetch `block_*` / `col_offset`).
    #[serde(default)]
    pub color_blocks: ColorBlocks,
    /// ASCII logo options (neofetch `ascii_*`).
    #[serde(default)]
    pub ascii: AsciiOptions,
    /// Logo backend (neofetch `backend`): ASCII art or a Kitty image.
    #[serde(default)]
    pub backend: Backend,
    /// PNG image source for the Kitty backend (neofetch `--source`).
    #[serde(default)]
    pub image_source: Option<PathBuf>,
    /// Image width in terminal cells for the Kitty backend.
    #[serde(default = "default_image_cols")]
    pub image_cols: u16,

    pub probes: Vec<ProbeConfig>,
}

impl NeofetchRendererConfig {
    pub fn default_all() -> Self {
        Self {
            probes: ProbeConfig::default_all(),
            ..Self::default()
        }
    }
}

impl Default for NeofetchRendererConfig {
    fn default() -> Self {
        Self {
            title: true,
            underline: true,
            col: true,
            separator: default_separator(),
            bold: default_bold(),
            underline_char: default_underline_char(),
            title_fqdn: false,
            colors: Vec::new(),
            color_blocks: ColorBlocks::default(),
            ascii: AsciiOptions::default(),
            backend: Backend::Ascii,
            image_source: None,
            image_cols: default_image_cols(),
            probes: ProbeConfig::default_neofetch(),
        }
    }
}

fn default_separator() -> String {
    ":".to_string()
}

fn default_bold() -> bool {
    true
}

fn default_underline_char() -> String {
    "-".to_string()
}

fn default_image_cols() -> u16 {
    40
}

/// Logo backend: ASCII art or a Kitty-graphics-protocol image (neofetch `backend`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    #[default]
    Ascii,
    Kitty,
    /// No logo (neofetch `--off`).
    Off,
}

/// Color-block grid options (neofetch `block_range`/`block_width`/
/// `block_height`/`col_offset`).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ColorBlocks {
    /// Inclusive `[start, end]` palette range to display.
    #[serde(default = "default_block_range")]
    pub range: [u8; 2],
    /// Width of each block, in spaces.
    #[serde(default = "default_block_width")]
    pub width: u16,
    /// Number of rows each block group spans.
    #[serde(default = "default_block_height")]
    pub height: u16,
    /// Left offset before the blocks; `None` = auto (align with the info column).
    #[serde(default)]
    pub offset: Option<u16>,
}

impl Default for ColorBlocks {
    fn default() -> Self {
        Self {
            range: default_block_range(),
            width: default_block_width(),
            height: default_block_height(),
            offset: None,
        }
    }
}

fn default_block_range() -> [u8; 2] {
    [0, 15]
}

fn default_block_width() -> u16 {
    3
}

fn default_block_height() -> u16 {
    1
}

/// ASCII logo options (neofetch `ascii_distro`/`ascii_colors`/`ascii_bold`).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AsciiOptions {
    /// Force a specific distro logo; `None` = auto-detect from the running OS.
    #[serde(default)]
    pub distro: Option<String>,
    /// Override the logo's `${c1}`..`${c6}` palette; empty = the logo's own colours.
    #[serde(default)]
    pub colors: Vec<u8>,
    /// Bold the logo (neofetch defaults this on).
    #[serde(default = "default_ascii_bold")]
    pub bold: bool,
}

impl Default for AsciiOptions {
    fn default() -> Self {
        Self {
            distro: None,
            colors: Vec::new(),
            bold: default_ascii_bold(),
        }
    }
}

fn default_ascii_bold() -> bool {
    true
}

/// Configuration for the JSON output renderer.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct JsonRendererConfig {
    pub probes: Vec<ProbeConfig>,
}

impl Default for JsonRendererConfig {
    fn default() -> Self {
        Self {
            probes: ProbeConfig::default_all(),
        }
    }
}
