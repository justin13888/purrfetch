//! The first battery's charge, from `/sys/class/power_supply`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use super::{
    read_trimmed,
    traits::{self, BatteryState, ReadoutError},
};

pub struct BatteryReadout;

impl traits::BatteryReadout for BatteryReadout {
    fn new() -> Self {
        BatteryReadout
    }

    fn percentage(&self) -> Result<u8, ReadoutError> {
        let battery = first_battery(Path::new("/sys/class/power_supply"))?;
        let text = read_trimmed(battery.join("capacity"))?;
        text.trim().parse().map_err(|e| {
            ReadoutError::Other(format!(
                "Could not parse the value '{text}' into a digit: {e:?}"
            ))
        })
    }

    fn status(&self) -> Result<BatteryState, ReadoutError> {
        let battery = first_battery(Path::new("/sys/class/power_supply"))?;
        battery_state(&fs::read_to_string(battery.join("status"))?)
    }
}

/// The first battery (`BAT*`) under `power_supply`.
fn first_battery(power_supply: &Path) -> Result<PathBuf, ReadoutError> {
    let mut batteries: Vec<PathBuf> = fs::read_dir(power_supply)
        .map_err(|_| ReadoutError::Other("No batteries detected.".to_string()))?
        .map_while(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("BAT"))
        .map(|e| e.path())
        .collect();
    batteries.sort();
    batteries
        .into_iter()
        .next()
        .ok_or_else(|| ReadoutError::Other("No batteries detected.".to_string()))
}

fn battery_state(status: &str) -> Result<BatteryState, ReadoutError> {
    match status.trim().to_lowercase().as_str() {
        "charging" => Ok(BatteryState::Charging),
        "discharging" | "full" => Ok(BatteryState::Discharging),
        s => Err(ReadoutError::Other(format!(
            "Got an unexpected value \"{s}\" reading battery status"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linux::testing::TempDir;

    #[test]
    fn battery_state_maps_full_to_discharging() {
        assert_eq!(battery_state("Charging\n").unwrap(), BatteryState::Charging);
        assert_eq!(
            battery_state("Discharging\n").unwrap(),
            BatteryState::Discharging
        );
        assert_eq!(battery_state("Full\n").unwrap(), BatteryState::Discharging);
        assert!(battery_state("Not charging\n").is_err());
    }

    #[test]
    fn first_battery_skips_adapters() {
        let dir = TempDir::new();
        for name in ["AC", "BAT1", "BAT0", "hidpp_battery_0"] {
            fs::create_dir_all(dir.0.join(name)).unwrap();
        }
        assert_eq!(first_battery(&dir.0).unwrap(), dir.0.join("BAT0"));
        assert!(first_battery(&dir.0.join("missing")).is_err());
    }
}
