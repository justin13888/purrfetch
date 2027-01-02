//! The `purr` command.

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
compile_error!("This crate is only supported on Linux, macOS, and Windows.");

mod commands;
mod logging;

use std::error::Error;

use clap::Parser;
use purr_lib::{
    cli::Cli,
    config::Config,
    renderer::{json::JsonRenderer, neofetch::NeofetchRenderer},
};
use tracing::{debug, info, info_span};

// TODO: Include 'libmacchina' version in version command

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = Cli::parse();
    #[cfg(feature = "profile")]
    let _guard = logging::init();
    #[cfg(not(feature = "profile"))]
    logging::init(args.verbose);
    debug!("Args: {:?}", args);

    if let Some(command) = args.command.take() {
        return commands::run(command);
    }

    // `--stdout` disables colour for the whole run via the NO_COLOR convention.
    if args.stdout {
        // SAFETY: still single-threaded here — set before any probe threads spawn.
        unsafe { std::env::set_var("NO_COLOR", "1") };
    }

    let config = args.apply_to(load_config(&args)?);
    debug!("Config: {:?}", config);
    render(config, &args)
}

/// The config before flags: the `--all` preset, the defaults under
/// `--no-config`, or else the config file, if there is one.
fn load_config(args: &Cli) -> Result<Config, Box<dyn Error>> {
    let _span = info_span!("config_load").entered();
    if args.all {
        return Ok(Config::default_all());
    }
    if args.no_config {
        return Ok(Config::default());
    }
    let path = args
        .config
        .clone()
        .unwrap_or_else(commands::default_config_path);
    match path.try_exists() {
        Ok(true) => Ok(Config::from_file(&path, None)?),
        Ok(false) => Ok(Config::default()),
        Err(e) => {
            info!("Using default config. Error checking config file: {:?}", e);
            Ok(Config::default())
        }
    }
}

#[cfg_attr(not(feature = "example"), allow(unused_variables))]
fn render(config: Config, args: &Cli) -> Result<(), Box<dyn Error>> {
    // `--example` swaps live probes for a curated preset's canned data.
    #[cfg(feature = "example")]
    let demo = args.example.map(|id| id.preset());

    match config {
        Config::Neofetch(neofetch_config) => {
            let renderer = {
                let _span = info_span!("renderer_init").entered();
                #[cfg(feature = "example")]
                match demo {
                    Some(preset) => NeofetchRenderer::new_demo(neofetch_config, preset),
                    None => NeofetchRenderer::new(neofetch_config),
                }
                #[cfg(not(feature = "example"))]
                NeofetchRenderer::new(neofetch_config)
            };
            let _span = info_span!("render").entered();
            renderer.draw()?;
        }
        Config::Json(json_config) => {
            let _span = info_span!("render").entered();
            #[cfg(feature = "example")]
            let renderer = match demo {
                Some(preset) => JsonRenderer::new_demo(json_config, preset),
                None => JsonRenderer::new(json_config),
            };
            #[cfg(not(feature = "example"))]
            let renderer = JsonRenderer::new(json_config);
            renderer.draw()?;
        }
    };

    Ok(())
}
