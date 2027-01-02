//! The config file: which renderer to use, what to show, and how.
//!
//! Values resolve as defaults, then the config file, then command-line flags.

mod error;
mod options;
mod probe;
mod renderer;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use error::{ConfigParseError, ConfigWriteError};
pub use options::{
    CoresMode, CpuOptions, DeOptions, DiskOptions, DiskSubtitle, DistroOptions, GpuOptions,
    GpuType, KernelOptions, LabeledOptions, MemoryOptions, MemoryUnit, PackageDisplay,
    PackagesOptions, ResolutionOptions, ShellOptions, Shorthand, SongOptions, SpeedType,
    UptimeFormat, UptimeOptions,
};
pub use probe::ProbeConfig;
pub use renderer::{
    AsciiOptions, Backend, ColorBlocks, JsonRendererConfig, NeofetchRendererConfig,
};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum Config {
    Neofetch(NeofetchRendererConfig),
    Json(JsonRendererConfig),
}

impl Config {
    /// Default config with all features enabled
    pub fn default_all() -> Self {
        Self::default_neofetch_all()
    }

    /// Default config replicating neofetch
    pub fn default_neofetch() -> Self {
        Self::Neofetch(NeofetchRendererConfig::default())
    }

    /// Default config replicating neofetch with all features enabled
    pub fn default_neofetch_all() -> Self {
        Self::Neofetch(NeofetchRendererConfig::default_all())
    }

    /// Default config emitting JSON.
    pub fn default_json() -> Self {
        Self::Json(JsonRendererConfig::default())
    }

    /// Load config from a file
    pub fn from_file(
        path: &Path,
        _renderer_override: Option<RendererOverride>,
    ) -> Result<Self, ConfigParseError> {
        // TODO: Support "extending" default configs
        // TODO: Implement renderer override
        toml::from_str(&std::fs::read_to_string(path)?).map_err(|e| e.into())
    }

    /// Write config to a file
    pub fn to_file(&self, path: &Path) -> Result<(), ConfigWriteError> {
        // Serialize to toml
        let toml = toml::to_string(self)?;
        // Write to file
        Ok(std::fs::write(path, toml)?)
    }

    /// Generate a default config file
    /// If the file already exists, it will not be overwritten
    pub fn generate_default(path: &Path) -> Result<(), ConfigWriteError> {
        if path.exists() {
            return Err(ConfigWriteError::Io(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "File already exists",
            )));
        }
        let config = Self::default();
        config.to_file(path)
        // TODO: Replace line above with custom serialization to include comments
    }

    /// The platform's per-user configuration directory for purr.
    pub fn get_config_dir() -> Option<PathBuf> {
        #[cfg(windows)]
        return std::env::var_os("APPDATA")
            .map(|dir| PathBuf::from(dir).join(r"justin13888\purr\config"));
        #[cfg(target_os = "macos")]
        return std::env::home_dir()
            .map(|home| home.join("Library/Application Support/net.justin13888.purr"));
        #[cfg(target_os = "linux")]
        return std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .or_else(|| std::env::home_dir().map(|home| home.join(".config")))
            .map(|dir| dir.join("purr"));
    }

    /// Mutable access to the active renderer's probe list (for CLI overrides).
    pub fn probes_mut(&mut self) -> &mut Vec<ProbeConfig> {
        match self {
            Config::Neofetch(c) => &mut c.probes,
            Config::Json(c) => &mut c.probes,
        }
    }

    /// Swap to a different renderer, preserving the probe list. A Neofetch
    /// config kept as Neofetch is returned untouched (no styling loss).
    pub fn with_renderer(self, target: RendererOverride) -> Self {
        match (target, &self) {
            (RendererOverride::Neofetch, Config::Neofetch(_)) => self,
            (RendererOverride::Neofetch, Config::Json(c)) => {
                Config::Neofetch(NeofetchRendererConfig {
                    probes: c.probes.clone(),
                    ..Default::default()
                })
            }
            (RendererOverride::Json, _) => Config::Json(JsonRendererConfig {
                probes: match self {
                    Config::Neofetch(c) => c.probes,
                    Config::Json(c) => c.probes,
                },
            }),
        }
    }

    pub const CONFIG_FILE_NAME: &'static str = "config.toml";
}

impl Default for Config {
    fn default() -> Self {
        Self::default_neofetch()
    }
}

pub enum RendererOverride {
    Neofetch,
    Json,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_dir_matches_the_directories_crate() {
        let dirs = directories::ProjectDirs::from("net", "justin13888", "purr").unwrap();
        assert_eq!(Config::get_config_dir().unwrap(), dirs.config_dir());
    }

    #[test]
    fn config_roundtrips_through_toml() {
        let cfg = Config::default();
        let serialized = toml::to_string(&cfg).expect("serialize");
        let back: Config = toml::from_str(&serialized).expect("deserialize");
        match back {
            Config::Neofetch(c) => assert!(!c.probes.is_empty()),
            Config::Json(_) => panic!("expected Neofetch"),
        }
    }

    #[test]
    fn probe_accepts_bare_label_and_table_forms() {
        let src = r#"
[Neofetch]
title = true
underline = true
col = true
probes = [
    { OS = "Operating System" },
    { CPU = { label = "Processor", cores = "physical" } },
]
"#;
        let cfg: Config = toml::from_str(src).expect("deserialize");
        match cfg {
            Config::Neofetch(c) => {
                assert_eq!(c.probes.len(), 2);
                assert_eq!(c.probes[0].label(), "Operating System");
                assert_eq!(c.probes[1].label(), "Processor");
                match &c.probes[1] {
                    ProbeConfig::CPU(o) => assert_eq!(o.cores, CoresMode::Physical),
                    other => panic!("expected CPU, got {other:?}"),
                }
            }
            Config::Json(_) => panic!("expected Neofetch"),
        }
    }
}
