//! Layering command-line flags onto a loaded config.

use super::Cli;
use crate::config::{
    Backend, Config, CoresMode, MemoryUnit, NeofetchRendererConfig, ProbeConfig, RendererOverride,
    UptimeFormat,
};

impl Cli {
    /// Layer the flags onto a loaded config (defaults < config < flags).
    pub fn apply_to(&self, config: Config) -> Config {
        let mut config = match self.renderer() {
            Some(renderer) => config.with_renderer(renderer),
            None => config,
        };
        if let Config::Neofetch(neofetch) = &mut config {
            self.apply_to_neofetch(neofetch);
        }
        // Per-field probe overrides apply to whichever renderer's probe list.
        for probe in config.probes_mut() {
            self.apply_to_probe(probe);
        }
        config
    }

    fn renderer(&self) -> Option<RendererOverride> {
        if self.json {
            Some(RendererOverride::Json)
        } else if self.neofetch {
            Some(RendererOverride::Neofetch)
        } else {
            None
        }
    }

    fn apply_to_neofetch(&self, c: &mut NeofetchRendererConfig) {
        if let Some(s) = &self.separator {
            c.separator = s.clone();
        }
        if self.no_bold || self.stdout {
            c.bold = false;
        }
        if let Some(u) = &self.underline_char {
            c.underline_char = u.clone();
        }
        if self.title_fqdn {
            c.title_fqdn = true;
        }
        if let Some(cl) = &self.colors {
            c.colors = parse_u8_list(cl);
        }
        if let Some(d) = &self.ascii_distro {
            c.ascii.distro = Some(d.clone());
        }
        if let Some(ac) = &self.ascii_colors {
            c.ascii.colors = parse_u8_list(ac);
        }
        if self.no_ascii_bold {
            c.ascii.bold = false;
        }
        if let Some(src) = &self.source {
            c.image_source = Some(src.clone());
            c.backend = Backend::Kitty;
        }
        if let Some(b) = &self.backend {
            c.backend = match b.as_str() {
                "kitty" => Backend::Kitty,
                "off" => Backend::Off,
                _ => Backend::Ascii,
            };
        }
        if self.off {
            c.backend = Backend::Off;
        }
        if self.logo {
            c.title = false;
            c.underline = false;
            c.col = false;
            c.probes.clear();
        }
    }

    fn apply_to_probe(&self, probe: &mut ProbeConfig) {
        match probe {
            ProbeConfig::Memory(o) => {
                if let Some(unit) = &self.memory_unit {
                    o.unit = match unit.as_str() {
                        "kib" => MemoryUnit::Kib,
                        "gib" => MemoryUnit::Gib,
                        _ => MemoryUnit::Mib,
                    };
                }
            }
            ProbeConfig::Uptime(o) => {
                if let Some(format) = &self.uptime_shorthand {
                    o.format = match format.as_str() {
                        "tiny" => UptimeFormat::Tiny,
                        "off" => UptimeFormat::Off,
                        _ => UptimeFormat::On,
                    };
                }
            }
            ProbeConfig::CPU(o) => {
                if let Some(cores) = &self.cpu_cores {
                    o.cores = match cores.as_str() {
                        "physical" => CoresMode::Physical,
                        "off" => CoresMode::Off,
                        _ => CoresMode::Logical,
                    };
                }
            }
            _ => {}
        }
    }
}

/// Parse a space/comma-separated list of 0-255 values (for colour overrides).
fn parse_u8_list(s: &str) -> Vec<u8> {
    s.split([',', ' '])
        .filter(|t| !t.is_empty())
        .filter_map(|t| t.parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;

    fn apply(flags: &[&str]) -> Config {
        let args = ["purr"].iter().chain(flags);
        Cli::try_parse_from(args)
            .unwrap()
            .apply_to(Config::default())
    }

    #[test]
    fn no_flags_leave_the_config_alone() {
        assert_eq!(
            format!("{:?}", apply(&[])),
            format!("{:?}", Config::default())
        );
    }

    #[test]
    fn renderer_flags_switch_the_renderer() {
        assert!(matches!(apply(&["--json"]), Config::Json(_)));
        assert!(matches!(apply(&["--neofetch"]), Config::Neofetch(_)));
    }

    #[test]
    fn field_flags_reach_the_probes_of_either_renderer() {
        for renderer in ["--json", "--neofetch"] {
            let mut config = apply(&[renderer, "--memory_unit", "gib", "--cpu_cores", "off"]);
            for probe in config.probes_mut() {
                match probe {
                    ProbeConfig::Memory(o) => assert!(matches!(o.unit, MemoryUnit::Gib)),
                    ProbeConfig::CPU(o) => assert!(matches!(o.cores, CoresMode::Off)),
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn logo_flags_resolve_in_order() {
        let Config::Neofetch(c) = apply(&["--source", "a.png", "--ascii_colors", "4, 6 999 1"])
        else {
            panic!("neofetch is the default renderer");
        };
        assert!(matches!(c.backend, Backend::Kitty));
        // Values that are not a colour are skipped.
        assert_eq!(c.ascii.colors, [4, 6, 1]);

        // `--off` wins over any other way to choose a backend.
        let Config::Neofetch(c) = apply(&["--source", "a.png", "--backend", "ascii", "--off"])
        else {
            panic!("neofetch is the default renderer");
        };
        assert!(matches!(c.backend, Backend::Off));
    }
}
