//! The battery for the cat's `BatteryChanged` (the Mac's `BatterySensor`: the internal battery's
//! charge, and whether the computer is on the charger; no battery reads "no level"):
//! - **Windows:** `GetSystemPowerStatus`, a plain call on the loop's thread.
//! - **Linux:** `/sys/class/power_supply/*` (R15): the batteries are the supplies of `type`
//!   Battery but a device's (`scope` Device: a mouse, a game pad), whatever their names; the level
//!   is the first in name order whose `capacity` reads. On the charger: a supply of `type` Mains
//!   is `online` (a dual-battery laptop's idle pack says "Not charging" while the other
//!   discharges); only where there is no Mains supply, the battery's `status`: `Charging`, `Full`
//!   and `Not charging` (held at a charge limit on the charger) count as on the charger.
//!
//! The loop's `SenseLoop` reads it every 30 s while the Battery switch is on
//! (`catav_shell::senses::battery_sense`); the sensor only reads.

use catav_shell::senses::BatteryReading;
use std::fs;
use std::path::Path;

const NONE: BatteryReading = BatteryReading {
    level: None,
    charging: false,
};

/// The battery under a `power_supply` directory (`/sys/class/power_supply`): no system battery
/// with a readable capacity (a whole percent, 0 to 100) reads as no battery.
pub fn read_sysfs(root: &Path) -> BatteryReading {
    let Ok(entries) = fs::read_dir(root) else {
        return NONE;
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    let word = |name: &str, file: &str| {
        fs::read_to_string(root.join(name).join(file))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };
    let mut mains = None;
    let mut battery = None;
    for name in &names {
        match word(name, "type").as_str() {
            "Mains" => {
                mains = Some(mains.unwrap_or(false) || word(name, "online") == "1");
            }
            "Battery" if battery.is_none() && word(name, "scope") != "Device" => {
                battery = word(name, "capacity")
                    .parse::<u32>()
                    .ok()
                    .filter(|p| *p <= 100)
                    .map(|percent| (percent, word(name, "status")));
            }
            _ => {}
        }
    }
    let Some((percent, status)) = battery else {
        return NONE;
    };
    BatteryReading {
        level: Some(f64::from(percent) / 100.0),
        charging: mains.unwrap_or(matches!(
            status.as_str(),
            "Charging" | "Full" | "Not charging"
        )),
    }
}

/// `SYSTEM_POWER_STATUS` as a reading: `ac` is `ACLineStatus` (1: on the charger), `flag` is
/// `BatteryFlag` (128: no system battery; 255: unknown) and `percent` is `BatteryLifePercent`
/// (255: unknown).
pub fn from_power_status(ac: u8, flag: u8, percent: u8) -> BatteryReading {
    if flag == 128 || flag == 255 || percent > 100 {
        return NONE;
    }
    BatteryReading {
        level: Some(f64::from(percent) / 100.0),
        charging: ac == 1,
    }
}

/// The battery now.
#[cfg(target_os = "linux")]
pub fn read() -> BatteryReading {
    read_sysfs(Path::new("/sys/class/power_supply"))
}

/// The battery now.
#[cfg(windows)]
pub fn read() -> BatteryReading {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a live SYSTEM_POWER_STATUS for the call to fill.
    if unsafe { GetSystemPowerStatus(&mut status) }.is_err() {
        return NONE;
    }
    from_power_status(
        status.ACLineStatus,
        status.BatteryFlag,
        status.BatteryLifePercent,
    )
}
