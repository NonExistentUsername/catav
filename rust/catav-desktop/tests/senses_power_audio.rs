//! The battery and the headphones, as the OS says them: the sysfs and `GetSystemPowerStatus`
//! readings, `pactl`'s sinks and Windows' endpoint form factors, reduced to a level, a charger
//! and a yes or no (no name leaves a reader). The OS calls stand behind these pure parts, tested
//! here on any OS.

use catav_core::behavior::module::ModuleID;
use catav_core::behavior::senses::stimulus::Stimulus;
use catav_core::behavior::settings_storage::MemoryStorage;
use catav_core::modules::headphones::headphones_changed::HeadphonesChanged;
use catav_desktop::senses::battery::{from_power_status, read_sysfs};
use catav_desktop::senses::headphones::{
    OnlyChanges, availability, endpoint_on, find_in_path, is_sink_or_server_event, pactl_on,
};
use catav_shell::app::Desktop;
use catav_shell::senses::BatteryReading;
use std::ffi::OsStr;
use std::fs;
use std::path::Path;

/// A supply's directory. The kernel names some after an address or a port (`hid-00:11:22-battery`,
/// `ucsi-source-psy-USBC000:001`); Windows can't create a name with a colon, so there it is a
/// dash. The reader under test only looks inside each directory, never at its name's characters.
fn dir_of(root: &Path, name: &str) -> std::path::PathBuf {
    root.join(if cfg!(windows) {
        name.replace(':', "-")
    } else {
        name.to_string()
    })
}

/// A power supply as the kernel shows it: its directory's files (`type`, `capacity`, `status`,
/// `online`, `scope`), each a line.
fn supply(root: &Path, name: &str, files: &[(&str, &str)]) {
    let dir = dir_of(root, name);
    fs::create_dir_all(&dir).unwrap();
    for (file, value) in files {
        fs::write(dir.join(file), format!("{value}\n")).unwrap();
    }
}

/// A system battery: `type` Battery, its `capacity` (none: no readable one) and `status`.
fn battery(root: &Path, name: &str, capacity: Option<&str>, status: &str) {
    let _ = fs::remove_file(dir_of(root, name).join("capacity"));
    let mut files = vec![("type", "Battery"), ("status", status)];
    files.extend(capacity.map(|c| ("capacity", c)));
    supply(root, name, &files);
}

/// The charger: `type` Mains, `online` 1 when plugged in.
fn mains(root: &Path, name: &str, online: bool) {
    supply(
        root,
        name,
        &[
            ("type", "Mains"),
            ("online", if online { "1" } else { "0" }),
        ],
    );
}

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("catav-power-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn battery_reads_sysfs() {
    let root = temp("sysfs");
    battery(&root, "BAT0", Some("57"), "Discharging");
    // Not batteries: the mains, and a mouse's battery (scope Device).
    mains(&root, "AC", false);
    supply(
        &root,
        "hidpp_battery_0",
        &[
            ("type", "Battery"),
            ("scope", "Device"),
            ("capacity", "90"),
            ("status", "Discharging"),
        ],
    );
    let r = read_sysfs(&root);
    assert_eq!(r.level, Some(0.57));
    assert!(!r.charging);

    // The charger in: on AC, whatever the battery says.
    mains(&root, "AC", true);
    battery(&root, "BAT0", Some("100"), "Full");
    assert_eq!(
        read_sysfs(&root),
        BatteryReading {
            level: Some(1.0),
            charging: true
        }
    );
    battery(&root, "BAT0", Some("80"), "Not charging");
    assert!(read_sysfs(&root).charging);
    fs::remove_dir_all(&root).unwrap();
}

/// R15: a ThinkPad's two batteries, the idle one "Not charging" while the other discharges: the
/// charger is the mains supply's `online`, not a battery's word.
#[test]
fn dual_batteries_take_the_charger_from_the_mains() {
    let root = temp("dual");
    battery(&root, "BAT0", Some("80"), "Not charging");
    battery(&root, "BAT1", Some("40"), "Discharging");
    mains(&root, "AC", false);
    let r = read_sysfs(&root);
    assert_eq!((r.level, r.charging), (Some(0.8), false));
    mains(&root, "AC", true);
    let r = read_sysfs(&root);
    assert_eq!((r.level, r.charging), (Some(0.8), true));
    // Any mains supply online counts (a dock's adapter and the laptop's own).
    mains(&root, "AC", false);
    mains(&root, "ADP1", true);
    assert!(read_sysfs(&root).charging);
    fs::remove_dir_all(&root).unwrap();
}

/// Without a mains supply the batteries' status says (R5): charging, full, or held at a charge
/// limit on the charger ("Not charging") count as on AC.
#[test]
fn without_a_mains_supply_the_status_says() {
    let root = temp("status");
    for (status, charging) in [
        ("Charging", true),
        ("Full", true),
        ("Not charging", true),
        ("Discharging", false),
        ("Unknown", false),
    ] {
        battery(&root, "BAT0", Some("80"), status);
        assert_eq!(read_sysfs(&root).charging, charging, "{status}");
    }
    fs::remove_dir_all(&root).unwrap();
}

/// A battery is any supply of `type` Battery but a device's (`scope` Device: a mouse, a
/// keyboard, a game pad), whatever its name.
#[test]
fn batteries_are_told_by_type_not_name() {
    let root = temp("names");
    supply(
        &root,
        "hid-00:11:22-battery",
        &[
            ("type", "Battery"),
            ("scope", "Device"),
            ("capacity", "30"),
            ("status", "Discharging"),
        ],
    );
    assert_eq!(
        read_sysfs(&root).level,
        None,
        "a mouse's battery isn't the computer's"
    );
    battery(&root, "CMB0", Some("66"), "Discharging");
    assert_eq!(read_sysfs(&root).level, Some(0.66));
    supply(
        &root,
        "macsmc-battery",
        &[
            ("type", "Battery"),
            ("scope", "System"),
            ("capacity", "12"),
            ("status", "Discharging"),
        ],
    );
    // The first in name order: CMB0.
    assert_eq!(read_sysfs(&root).level, Some(0.66));
    fs::remove_dir_all(root.join("CMB0")).unwrap();
    assert_eq!(read_sysfs(&root).level, Some(0.12));
    // A USB charger port isn't a battery either.
    supply(
        &root,
        "ucsi-source-psy-USBC000:001",
        &[("type", "USB"), ("online", "0")],
    );
    assert_eq!(read_sysfs(&root).level, Some(0.12));
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn several_batteries_use_the_first_that_reads() {
    let root = temp("several");
    battery(&root, "BAT1", Some("40"), "Charging");
    battery(&root, "BAT0", None, "Unknown"); // no readable capacity
    assert_eq!(read_sysfs(&root).level, Some(0.4));
    battery(&root, "BAT0", Some("80"), "Discharging");
    let r = read_sysfs(&root);
    assert_eq!((r.level, r.charging), (Some(0.8), false));
    // Garbage and out-of-range values.
    battery(&root, "BAT0", Some("lots"), "Discharging");
    assert_eq!(read_sysfs(&root).level, Some(0.4));
    battery(&root, "BAT1", Some("250"), "Discharging");
    battery(&root, "BAT0", Some("-3"), "Discharging");
    assert_eq!(read_sysfs(&root).level, None);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn no_battery_reads_none() {
    let none = BatteryReading {
        level: None,
        charging: false,
    };
    let root = temp("none");
    assert_eq!(read_sysfs(&root), none);
    mains(&root, "AC", true);
    assert_eq!(read_sysfs(&root), none);
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(read_sysfs(&root.join("missing")), none);
    // Windows: no system battery (flag 128), or a percent it doesn't know (255).
    assert_eq!(from_power_status(1, 128, 255), none);
    assert_eq!(from_power_status(1, 255, 255), none);
    assert_eq!(from_power_status(0, 8, 255).level, None);
}

#[test]
fn power_status_maps_to_a_reading() {
    assert_eq!(
        from_power_status(0, 1, 57),
        BatteryReading {
            level: Some(0.57),
            charging: false
        }
    );
    // On the charger, whether charging (flag 8) or full.
    assert!(from_power_status(1, 8, 57).charging);
    assert!(from_power_status(1, 1, 100).charging);
    // Unknown line status: not on AC.
    assert!(!from_power_status(255, 1, 50).charging);
    assert_eq!(from_power_status(0, 1, 200).level, None);
}

/// `pactl --format=json list sinks`, as much as the reader looks at.
fn sink(
    name: &str,
    bus: &str,
    form: Option<&str>,
    desc: &str,
    ports: &[(&str, &str)],
    active: &str,
) -> String {
    let form = form.map_or(String::new(), |f| format!(r#","device.form_factor":"{f}""#));
    let ports: Vec<String> = ports
        .iter()
        .map(|(n, t)| format!(r#"{{"name":"{n}","description":"{n}","type":"{t}","priority":1,"availability":"available"}}"#))
        .collect();
    format!(
        r#"{{"index":1,"state":"RUNNING","name":"{name}","description":"{desc}","mute":false,"properties":{{"device.bus":"{bus}","device.description":"{desc}"{form}}},"ports":[{}],"active_port":"{active}"}}"#,
        ports.join(",")
    )
}

fn list(sinks: &[String]) -> String {
    format!("[{}]", sinks.join(","))
}

#[test]
fn pactl_json_finds_headphones() {
    let jack = sink(
        "alsa_output.pci.analog-stereo",
        "pci",
        Some("internal"),
        "Built-in Audio Analog Stereo",
        &[
            ("analog-output-speaker", "Speaker"),
            ("analog-output-headphones", "Headphones"),
        ],
        "analog-output-headphones",
    );
    let speaker = jack.replace(
        r#""active_port":"analog-output-headphones""#,
        r#""active_port":"analog-output-speaker""#,
    );
    let bluetooth = sink(
        "bluez_output.AA.1",
        "bluetooth",
        Some("headset"),
        "WH-1000XM4",
        &[("headset-output", "Headset")],
        "headset-output",
    );
    let bt_speaker = sink(
        "bluez_output.BB.1",
        "bluetooth",
        Some("speaker"),
        "JBL Flip",
        &[("speaker-output", "Speaker")],
        "speaker-output",
    );
    let bt_phones = sink(
        "bluez_output.CC.1",
        "bluetooth",
        Some("headphone"),
        "Buds",
        &[],
        "",
    );
    let usb = sink(
        "alsa_output.usb-1",
        "usb",
        None,
        "Logitech USB Headset Analog Stereo",
        &[("analog-output", "Analog")],
        "analog-output",
    );
    let usb_dac = sink(
        "alsa_output.usb-2",
        "usb",
        None,
        "FiiO DAC",
        &[("analog-output", "Analog")],
        "analog-output",
    );
    let hdmi = sink(
        "alsa_output.hdmi-1",
        "pci",
        None,
        "HDMI / DisplayPort",
        &[("hdmi-output-0", "HDMI")],
        "hdmi-output-0",
    );

    assert!(pactl_on(
        &list(&[jack.clone(), hdmi.clone()]),
        "alsa_output.pci.analog-stereo"
    ));
    assert!(!pactl_on(
        &list(&[speaker]),
        "alsa_output.pci.analog-stereo"
    ));
    assert!(pactl_on(
        &list(std::slice::from_ref(&bluetooth)),
        "bluez_output.AA.1"
    ));
    assert!(!pactl_on(&list(&[bt_speaker]), "bluez_output.BB.1"));
    // Bluetooth with no form factor: the Mac's rule, always; with hands-free, on; others off.
    let bt_unknown = sink(
        "bluez_output.DD.1",
        "bluetooth",
        None,
        "Some Device",
        &[],
        "",
    );
    let bt_handsfree = sink(
        "bluez_output.EE.1",
        "bluetooth",
        Some("hands-free"),
        "Phone",
        &[],
        "",
    );
    assert!(pactl_on(&list(&[bt_unknown]), "bluez_output.DD.1"));
    assert!(pactl_on(&list(&[bt_handsfree]), "bluez_output.EE.1"));
    for form in ["car", "hifi", "portable", "speaker"] {
        let other = sink(
            "bluez_output.FF.1",
            "bluetooth",
            Some(form),
            "Thing",
            &[],
            "",
        );
        assert!(!pactl_on(&list(&[other]), "bluez_output.FF.1"), "{form}");
    }
    assert!(pactl_on(&list(&[bt_phones]), "bluez_output.CC.1"));
    assert!(pactl_on(
        &list(&[usb.clone(), hdmi.clone()]),
        "alsa_output.usb-1"
    ));
    assert!(!pactl_on(&list(&[usb_dac]), "alsa_output.usb-2"));
    assert!(!pactl_on(
        &list(&[hdmi.clone(), jack, bluetooth]),
        "alsa_output.hdmi-1"
    ));
    // The default sink is the one that counts: a headset that isn't it says nothing.
    assert!(!pactl_on(&list(&[usb, hdmi.clone()]), "alsa_output.hdmi-1"));
    // No such sink, no sinks, and not JSON at all.
    assert!(!pactl_on(&list(&[hdmi]), "gone"));
    assert!(!pactl_on("[]", "x"));
    assert!(!pactl_on("Failure: Connection refused", "x"));
    assert!(!pactl_on("", ""));
}

#[test]
fn windows_endpoints_map_to_headphones() {
    // Form factor: Headphones (3) and Headset (5), whatever the connection.
    assert!(endpoint_on(Some(3), "", ""));
    assert!(endpoint_on(Some(5), "HDAUDIO", "Speakers"));
    // Speakers (1), HDMI (9), SPDIF (8), line level (2): no.
    for form in [0, 1, 2, 4, 6, 8, 9, 10] {
        assert!(
            !endpoint_on(Some(form), "HDAUDIO", "Speakers (Realtek)"),
            "{form}"
        );
    }
    // Bluetooth (R16, Linux's R6): a form factor other than Headphones or Headset is off (a
    // speaker, a car kit); with none, the Mac's rule (Bluetooth counts). USB ones by name.
    assert!(!endpoint_on(Some(1), "BTHENUM", "JBL Flip"));
    for form in [0, 1, 2, 4, 6, 8, 9, 10] {
        assert!(!endpoint_on(Some(form), "BTHENUM", "Headphones"), "{form}");
    }
    assert!(endpoint_on(Some(3), "BTHENUM", "WH-1000XM4"));
    assert!(endpoint_on(Some(5), "BTHHFENUM", "Hands-Free"));
    assert!(endpoint_on(None, "BTHENUM", "JBL Flip"));
    assert!(endpoint_on(None, "BTHHFENUM", "Hands-Free"));
    assert!(endpoint_on(
        Some(1),
        "USB",
        "Speakers (Logitech USB Headset)"
    ));
    assert!(!endpoint_on(Some(1), "USB", "Speakers (FiiO DAC)"));
    assert!(!endpoint_on(None, "HDAUDIO", "Headphones"));
    assert!(!endpoint_on(None, "", ""));
}

#[test]
fn subscribe_events_for_sinks_and_the_server_are_noticed() {
    assert!(is_sink_or_server_event("Event 'change' on sink #3"));
    assert!(is_sink_or_server_event("Event 'new' on sink #0"));
    assert!(is_sink_or_server_event(
        "Event 'change' on server #4294967295"
    ));
    assert!(!is_sink_or_server_event("Event 'new' on sink-input #7"));
    assert!(!is_sink_or_server_event("Event 'change' on source #1"));
    assert!(!is_sink_or_server_event("Event 'remove' on card #2"));
    assert!(!is_sink_or_server_event(""));
}

#[test]
fn headphones_send_only_changes() {
    let mut only = OnlyChanges::new();
    // The first reading is sent whatever it is (the cat starts knowing), then only changes.
    assert_eq!(only.next(false), Some(HeadphonesChanged { on: false }));
    assert_eq!(only.next(false), None);
    assert_eq!(only.next(true), Some(HeadphonesChanged { on: true }));
    assert_eq!(only.next(true), None);
    assert_eq!(only.next(false), Some(HeadphonesChanged { on: false }));
    // They are stimuli the cat takes.
    fn is_stimulus<S: Stimulus>(_: &S) {}
    is_stimulus(&HeadphonesChanged { on: true });
}

#[test]
fn missing_pactl_makes_headphones_unavailable() {
    let dir = temp("path");
    assert!(!find_in_path(OsStr::new("")));
    assert!(!find_in_path(dir.as_os_str()));
    let pactl = dir.join("pactl");
    fs::write(&pactl, "#!/bin/sh\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert!(!find_in_path(dir.as_os_str()), "not executable");
        fs::set_permissions(&pactl, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let joined = std::env::join_paths([Path::new("/nonexistent-catav"), dir.as_path()]).unwrap();
    assert!(find_in_path(&joined));
    fs::remove_dir_all(&dir).unwrap();

    // Without it, Settings says so and the cat isn't offered a switch.
    let desktop = Desktop::with_availability(availability(false));
    let sections = desktop.sections(&desktop.load_settings(&MemoryStorage::new()));
    let phones = sections
        .iter()
        .find(|s| s.id == ModuleID::HEADPHONES)
        .unwrap();
    assert!(!phones.available);
    assert!(!phones.on);
    // The rest of the desktop's list is unchanged, and a computer with a sound server has it.
    for id in Desktop::unavailable().unavailable() {
        assert!(!availability(true).is_available(id));
        assert!(!availability(false).is_available(id));
    }
    let desktop = Desktop::with_availability(availability(true));
    let sections = desktop.sections(&desktop.load_settings(&MemoryStorage::new()));
    assert!(
        sections
            .iter()
            .find(|s| s.id == ModuleID::HEADPHONES)
            .unwrap()
            .available
    );
}

/// The OS readers on this computer: whatever they answer (a CI box may have no battery, no
/// sound card or no `pactl`), they answer without trouble, and the headphones' reader stops at
/// once when dropped (its `pactl subscribe`, if any, killed and reaped).
#[cfg(any(windows, target_os = "linux"))]
static READERS: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(any(windows, target_os = "linux"))]
#[test]
fn the_os_readers_read_and_stop() {
    let _one_at_a_time = READERS.lock().unwrap_or_else(|e| e.into_inner());
    use catav_desktop::senses::headphones::Headphones;
    use std::time::{Duration, Instant};

    let battery = catav_desktop::senses::battery::read();
    assert!(battery.level.is_none_or(|l| (0.0..=1.0).contains(&l)));
    assert!(battery.level.is_some() || !battery.charging);

    let reader = Headphones::start();
    std::thread::sleep(Duration::from_millis(300));
    let answer: Option<bool> = reader.latest();
    println!("battery {battery:?}, headphones {answer:?}");
    let before = Instant::now();
    drop(reader);
    assert!(
        before.elapsed() < Duration::from_secs(5),
        "stopping waits for nothing"
    );
}

/// Against a real sound server (set `CATAV_REAL_PACTL=1` where PulseAudio or PipeWire runs with a
/// sink): the reader answers, follows the default sink and leaves no `pactl subscribe` behind.
#[cfg(target_os = "linux")]
#[test]
fn a_real_pactl_answers_and_is_reaped() {
    use catav_desktop::senses::headphones::Headphones;
    use std::process::Command;
    use std::time::{Duration, Instant};

    if std::env::var_os("CATAV_REAL_PACTL").is_none() {
        return;
    }
    let _one_at_a_time = READERS.lock().unwrap_or_else(|e| e.into_inner());
    let subscribers = || {
        fs::read_dir("/proc")
            .unwrap()
            .filter_map(|e| fs::read(e.ok()?.path().join("cmdline")).ok())
            .filter(|c| c.starts_with(b"pactl\0subscribe"))
            .count()
    };
    let reader = Headphones::start();
    let start = Instant::now();
    while reader.latest().is_none() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(
        reader.latest(),
        Some(false),
        "a null sink is not headphones"
    );
    assert_eq!(subscribers(), 1);

    // A sink with a worn name on a USB bus becomes the default: a change event, and the
    // answer follows (only the event can make it: nothing else reads again).
    let pactl = |args: &[&str]| Command::new("pactl").args(args).output().unwrap();
    let made = pactl(&[
        "load-module",
        "module-null-sink",
        "sink_name=cat_test",
        r#"sink_properties="device.description=USB_Headset device.bus=usb""#,
    ]);
    let module = String::from_utf8_lossy(&made.stdout).into_owned();
    assert!(!module.trim().is_empty(), "the sink was made: {made:?}");
    assert!(pactl(&["set-default-sink", "cat_test"]).status.success());
    let start = Instant::now();
    while reader.latest() != Some(true) && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(reader.latest(), Some(true), "the event made it re-read");
    pactl(&["unload-module", module.trim()]);
    drop(reader);
    assert_eq!(subscribers(), 0, "the child is killed and reaped");
}
