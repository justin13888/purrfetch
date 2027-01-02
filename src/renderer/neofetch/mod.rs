//! The neofetch-style report: an info block beside a logo.

mod clip;
mod colors;
#[cfg(all(test, feature = "example"))]
mod demo_tests;
mod kitty;
mod logo;
mod page;

use std::io::{IsTerminal, Write};

use tracing::debug;

#[cfg(feature = "example")]
use crate::demo::DemoPreset;
use crate::{
    config::NeofetchRendererConfig,
    probe::{ProbeList, ProbeResultValue, general_readout},
    term,
};

use super::{RendererError, execute_probes_streaming};
use clip::ClipWriter;
use logo::Logo;
use page::Page;

pub struct NeofetchRenderer {
    config: NeofetchRendererConfig,
    probe_list: ProbeList,
    #[cfg(feature = "example")]
    /// `Some` when rendering curated example data (`--example`) — the probe
    /// list is canned and the title/logo identity comes from the preset.
    demo: Option<&'static DemoPreset>,
}

impl Default for NeofetchRenderer {
    fn default() -> Self {
        Self::new(NeofetchRendererConfig::default())
    }
}

impl NeofetchRenderer {
    pub fn new(config: NeofetchRendererConfig) -> Self {
        let probe_list = config
            .probes
            .iter()
            .map(|p| p.get_funcs())
            .collect::<Vec<_>>();
        Self {
            config,
            probe_list,
            #[cfg(feature = "example")]
            demo: None,
        }
    }

    /// Render `preset`'s curated data instead of live probes. The preset picks
    /// the logo unless the config (e.g. `--ascii_distro`) already forces one.
    #[cfg(feature = "example")]
    pub fn new_demo(mut config: NeofetchRendererConfig, preset: &'static DemoPreset) -> Self {
        crate::demo::normalize_probes(&mut config.probes);
        if config.ascii.distro.is_none() {
            config.ascii.distro = Some(preset.distro.to_string());
        }
        let probe_list = config
            .probes
            .iter()
            .map(|p| (p.label().to_string(), preset.probe_fn(p.probe_type())))
            .collect();
        Self {
            config,
            probe_list,
            demo: Some(preset),
        }
    }

    /// Resolve the `username@hostname` shown in the title, honouring
    /// `title_fqdn`. Single source of truth for the ASCII and image paths.
    fn title_identity(&self) -> Result<(String, String), RendererError> {
        #[cfg(feature = "example")]
        if let Some(preset) = self.demo {
            return Ok((preset.username.to_string(), preset.hostname.to_string()));
        }
        use crate::readout::traits::GeneralReadout as _;
        let username = general_readout().username()?;
        let hostname = title_hostname(general_readout().hostname()?, self.config.title_fqdn);
        Ok((username, hostname))
    }

    /// The distro whose logo (and tint) is shown: an explicit `ascii_distro`
    /// wins, then the demo preset, then live detection.
    fn logo_distro(&self) -> String {
        if let Some(distro) = &self.config.ascii.distro {
            return distro.clone();
        }
        #[cfg(feature = "example")]
        if let Some(preset) = self.demo {
            return preset.distro.to_string();
        }
        use crate::readout::traits::GeneralReadout as _;
        general_readout()
            .distribution()
            .or_else(|_| general_readout().os_name())
            .unwrap_or_else(|_| "Linux".to_string())
    }

    pub fn draw(&self) -> Result<(), RendererError> {
        term::enable_ansi();
        // The Kitty image backend short-circuits the ASCII renderer when it
        // applies; otherwise it returns false and we fall through to ASCII.
        if self.draw_image()? {
            return Ok(());
        }

        let stdout = std::io::stdout();
        let is_tty = stdout.is_terminal();
        let width = if is_tty { term::width() } else { None };
        let w = ClipWriter::new(std::io::BufWriter::new(stdout.lock()), width);
        self.draw_ascii(w, is_tty)
    }

    /// Render the logo and info block to `w`, filling values in progressively
    /// with cursor movement when `is_tty`.
    fn draw_ascii<W: Write>(&self, w: ClipWriter<W>, is_tty: bool) -> Result<(), RendererError> {
        let distro = self.logo_distro();
        debug!("Logo distro: {}", distro);
        let identity = self
            .config
            .title
            .then(|| self.title_identity())
            .transpose()?;
        let labels: Vec<&str> = self.probe_list.iter().map(|(l, _)| l.as_str()).collect();

        let mut page = Page::new(w, &self.config, Logo::new(&distro, &self.config));
        page.heading(identity)?;
        if is_tty {
            page.values_progressively(&labels, |on_ready| self.gather(on_ready))?;
        } else {
            page.values(&labels, &self.gather(&mut |_, _| {}))?;
        }
        page.color_blocks()?;
        page.finish()?;
        Ok(())
    }

    /// Run every probe and format its values, in the configured order; a probe
    /// that failed has none. `on_ready` sees each probe's index and values as
    /// soon as they are in.
    fn gather(&self, on_ready: &mut dyn FnMut(usize, &[String])) -> Vec<Vec<String>> {
        let mut values = vec![Vec::new(); self.probe_list.len()];
        execute_probes_streaming(&self.probe_list, |index, _, result| {
            let probe = &self.config.probes[index];
            values[index] = match result {
                Some(ProbeResultValue::Single(v)) => vec![probe.format_value(&v)],
                Some(ProbeResultValue::Multiple(vs)) => {
                    vs.iter().map(|v| probe.format_value(v)).collect()
                }
                None => Vec::new(),
            };
            on_ready(index, &values[index]);
        });
        values
    }
}

/// Apply neofetch's `title_fqdn` semantics: off (default) strips the domain
/// (`host.example.com` → `host`, matching neofetch's `${hostname/.*}` — on
/// macOS this drops the `.local` suffix), on keeps the hostname as reported.
fn title_hostname(hostname: String, fqdn: bool) -> String {
    if !fqdn && let Some((short, _)) = hostname.split_once('.') {
        return short.to_string();
    }
    hostname
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_fqdn_off_strips_domain() {
        assert_eq!(title_hostname("host.example.com".into(), false), "host");
        assert_eq!(title_hostname("mac.local".into(), false), "mac");
        assert_eq!(title_hostname("plain".into(), false), "plain");
    }

    #[test]
    fn title_fqdn_on_keeps_hostname_as_reported() {
        assert_eq!(
            title_hostname("host.example.com".into(), true),
            "host.example.com"
        );
        assert_eq!(title_hostname("plain".into(), true), "plain");
    }
}
