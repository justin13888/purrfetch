//! The subcommands, which manage the config file.

use std::{error::Error, path::PathBuf};

use purr_lib::{
    cli::{Command, GenerateCommandArgs},
    config::Config,
};
use tracing::debug;

pub fn run(command: Command) -> Result<(), Box<dyn Error>> {
    match command {
        Command::Generate(args) => generate(&args),
        Command::ConfigPath => {
            println!("{}", default_config_path().display());
            Ok(())
        }
    }
}

/// Where the config file is looked up without `--config`.
pub fn default_config_path() -> PathBuf {
    Config::get_config_dir()
        .expect("Could not determine config directory")
        .join(Config::CONFIG_FILE_NAME)
}

/// Write the chosen preset to the default path, unless a file is there.
fn generate(args: &GenerateCommandArgs) -> Result<(), Box<dyn Error>> {
    let config_path = default_config_path();
    debug!("Default config path: {:?}", config_path);

    if let Some(config_dir) = config_path.parent()
        && !config_dir.exists()
    {
        std::fs::create_dir_all(config_dir)?;
        println!("Config directory created successfully");
    }
    if config_path.try_exists()? {
        println!("Config file already exists, skipping generation");
        return Ok(());
    }

    let config = match (args.neofetch, args.all) {
        (true, true) => Config::default_neofetch_all(),
        (true, false) => Config::default_neofetch(),
        (false, true) => Config::default_all(),
        (false, false) => Config::default(),
    };
    config.to_file(&config_path)?;
    println!("Config file generated successfully");
    Ok(())
}
