//! The instance-free queries through the C ABI (the contract's "Instance-free JSON queries"), called
//! as Settings, the store and the sensors call them: the catalog and the theme's options and
//! swatches, the settings store's reads and writes, bedtime and the senses' wants. The core's own
//! functions are the oracle.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::modes::mode_traits::StatusText;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings::{
    ModuleSettings, SettingKind, SettingSpec, SettingValue,
};
use catav_core::behavior::module_settings_store::ModuleSettingsStore;
use catav_core::behavior::settings_storage::{MemoryStorage, SettingsStorage};
use catav_core::modules::battery::battery_module::BatteryModule;
use catav_core::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use catav_core::modules::music::music_fact::AudioActivity;
use catav_core::modules::music::music_module::MusicModule;
use catav_core::modules::popcorn::video_playing_changed::VideoSense;
use catav_core::modules::sleep::sleep_module::SleepModule;
use catav_draw::theme::{Accessory, CatTheme, EyeColor, FurColor, KeyboardFinish};
use catav_ffi::*;
use serde_json::{Map, Value, json};
use std::ffi::{CStr, CString, c_char};
use std::ptr;

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}

/// A returned string as JSON, freed; `None` for NULL.
fn take(p: *mut c_char) -> Option<Value> {
    if p.is_null() {
        return None;
    }
    let text = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_string();
    unsafe { catav_string_free(p) };
    Some(serde_json::from_str(&text).expect("the core's JSON parses"))
}

fn catalog() -> Value {
    take(catav_catalog_json()).expect("the catalog")
}

fn load(snapshot: &str) -> Option<Value> {
    take(unsafe { catav_settings_load(c(snapshot).as_ptr()) })
}

fn save(settings: &str) -> Option<Value> {
    take(unsafe { catav_settings_save(c(settings).as_ptr()) })
}

fn is_bedtime(settings: &str, minute: i32) -> bool {
    unsafe { catav_is_bedtime(c(settings).as_ptr(), minute) }
}

fn wanted(settings: &str) -> Option<Value> {
    take(unsafe { catav_senses_wanted(c(settings).as_ptr()) })
}

fn classify(processes: &str, own: &str) -> Option<Value> {
    take(unsafe { catav_audio_classify(c(processes).as_ptr(), c(own).as_ptr()) })
}

fn palette(theme: &str) -> Option<Value> {
    take(unsafe { catav_theme_palette_json(c(theme).as_ptr()) })
}

/// A value as the contract writes it: `true`/`false` or a number.
fn value(v: SettingValue) -> Value {
    match v {
        SettingValue::Bool(b) => json!(b),
        SettingValue::Number(n) => json!(n),
    }
}

/// `settings` as the contract's `Settings` JSON.
fn settings_json(settings: &ModuleSettings) -> String {
    let map: Map<String, Value> = settings
        .entries()
        .into_iter()
        .map(|(k, v)| (k, value(v)))
        .collect();
    Value::Object(map).to_string()
}

/// The JSON's settings back as `ModuleSettings` entries, sorted.
fn entries(json: &Value) -> Vec<(String, SettingValue)> {
    let mut out: Vec<(String, SettingValue)> = json
        .as_object()
        .expect("an object")
        .iter()
        .map(|(k, v)| {
            let v = match v {
                Value::Bool(b) => SettingValue::Bool(*b),
                other => SettingValue::Number(other.as_f64().expect("a number")),
            };
            (k.clone(), v)
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Every switch and option of the standard catalog set away from its default (a place set, with
/// its coordinates): the settings that touch every module key.
fn every_key_changed() -> ModuleSettings {
    let mut s = ModuleSettings::new();
    for (i, module) in BehaviorCatalog::standard()
        .settings_order()
        .iter()
        .enumerate()
    {
        s.set_on(module.id(), !module.enabled_by_default());
        for spec in module.settings() {
            let changed = match spec.default_value {
                SettingValue::Bool(b) => SettingValue::Bool(!b),
                SettingValue::Number(n) => SettingValue::Number(n + 1.5 + i as f64),
            };
            s.set_spec(&spec, changed);
            if let SettingKind::Location {
                latitude,
                longitude,
            } = spec.kind
            {
                s.set(latitude, 48.9);
                s.set(longitude, -2.3);
            }
        }
    }
    s
}

#[test]
fn catalog_lists_settings_order() {
    let json = catalog();
    let core = BehaviorCatalog::standard();
    let modules = json["modules"].as_array().expect("the modules");

    // Settings › Behavior's order: the switchable features by their ranking, not the catalog's.
    let ids: Vec<&str> = modules.iter().map(|m| m["id"].as_str().unwrap()).collect();
    let ranking: Vec<&str> = BehaviorCatalog::SETTINGS_RANKING
        .iter()
        .map(|id| id.name())
        .collect();
    assert_eq!(ids, ranking);
    assert_eq!(ids[..3], ["sleep", "routines", "welcomeBack"]);

    // Each module as the core declares it: names, switch, options and previews.
    for (m, module) in modules.iter().zip(core.settings_order()) {
        assert_eq!(m["title"], module.title());
        assert_eq!(m["summary"], module.summary());
        assert_eq!(m["switchable"], true);
        assert_eq!(m["enabledByDefault"], module.enabled_by_default());
        let specs = m["settings"].as_array().unwrap();
        assert_eq!(specs.len(), module.settings().len(), "{}", module.id());
        for (s, spec) in specs.iter().zip(module.settings()) {
            check_spec(s, &spec);
        }
        let previews: Vec<Value> = module
            .previews()
            .iter()
            .map(|p| json!({"id": p.id, "title": p.title, "when": p.when}))
            .collect();
        assert_eq!(m["previews"], Value::Array(previews), "{}", module.id());
    }
    assert_eq!(modules[0]["enabledByDefault"], true);
    let breaks = modules
        .iter()
        .find(|m| m["id"] == "breakReminders")
        .unwrap();
    assert_eq!(breaks["enabledByDefault"], false);

    // Every kind's shape, written out.
    let sleep = &modules[0]["settings"];
    assert_eq!(sleep[0]["storageKey"], "sleep.fallAsleepAfter");
    assert_eq!(sleep[0]["kind"]["choice"][0], json!(["30 seconds", 30.0]));
    assert_eq!(sleep[0]["default"], json!(120.0));
    assert_eq!(sleep[1]["kind"], json!({"toggle": {}}));
    assert_eq!(sleep[1]["default"], json!(true));
    assert_eq!(sleep[2]["kind"], json!({"timeOfDay": {}}));
    assert_eq!(sleep[2]["shownWhen"], "bedtime");
    assert!(sleep[0].get("footnote").is_none() && sleep[0].get("shownWhen").is_none());
    let module = |id: &str| modules.iter().find(|m| m["id"] == id).unwrap().clone();
    assert_eq!(
        module("petting")["settings"][1]["kind"],
        json!({"slider": [0.05, 1.0]})
    );
    let backlight = module("keyboardBacklight");
    assert!(backlight["settings"][0]["footnote"].is_string());
    assert_eq!(
        backlight["settings"][1]["shownWhenEquals"],
        json!(["mode", 2.0])
    );
    assert_eq!(
        module("nightEyes")["settings"][1]["kind"],
        json!({"location": {"latitude": "nightEyes.latitude", "longitude": "nightEyes.longitude"}})
    );

    // The menu's status line for every mode of the tree.
    let texts = json["statusText"].as_object().unwrap();
    assert_eq!(texts.len(), core.modes().specs().len());
    for spec in core.modes().specs() {
        let text = core.modes().resolved(spec.id).get::<StatusText>().text;
        assert_eq!(texts[spec.id.name()], text, "{}", spec.id.name());
    }
    assert_eq!(texts["asleep"], "Napping");
    assert_eq!(texts["cat"], "Keeping you company");

    // Sleep's "Fall asleep after" default, for the shell's `BrainConfig.sleepDelay`.
    assert_eq!(
        json["sleepDelay"],
        json!(SleepModule::FALL_ASLEEP_AFTER.default_value)
    );
    assert_eq!(json["sleepDelay"], json!(120.0));
}

/// `s` is `spec` in the contract's `Spec` shape.
fn check_spec(s: &Value, spec: &SettingSpec) {
    let key = &spec.storage_key;
    assert_eq!(s["storageKey"], *key);
    assert_eq!(s["title"], spec.title, "{key}");
    assert_eq!(
        s.get("footnote").and_then(Value::as_str),
        spec.footnote,
        "{key}"
    );
    assert_eq!(s["default"], value(spec.default_value), "{key}");
    assert_eq!(
        s.get("shownWhen").and_then(Value::as_str),
        spec.shown_when,
        "{key}"
    );
    assert_eq!(
        s.get("shownWhenEquals").cloned(),
        spec.shown_when_equals.map(|(n, v)| json!([n, v])),
        "{key}"
    );
    let kind = match &spec.kind {
        SettingKind::Toggle => json!({"toggle": {}}),
        SettingKind::Choice(choices) => json!({"choice": choices
            .iter()
            .map(|(t, v)| json!([t, v]))
            .collect::<Vec<_>>()}),
        SettingKind::Slider(range) => json!({"slider": [range.start(), range.end()]}),
        SettingKind::TimeOfDay => json!({"timeOfDay": {}}),
        SettingKind::Location {
            latitude,
            longitude,
        } => json!({"location": {
            "latitude": latitude.storage_key(),
            "longitude": longitude.storage_key(),
        }}),
    };
    assert_eq!(s["kind"], kind, "{key}");
}

#[test]
fn theme_options_and_palettes() {
    let options = take(catav_theme_options_json()).expect("the options");
    let option = |raw: &str, name: &str| json!({"raw": raw, "name": name});
    let fur = FurColor::ALL.map(|c| option(c.raw_value(), c.display_name()));
    let eyes = EyeColor::ALL.map(|c| option(c.raw_value(), c.display_name()));
    let accessory = Accessory::ALL.map(|c| option(c.raw_value(), c.display_name()));
    let keyboard = KeyboardFinish::ALL.map(|c| option(c.raw_value(), c.display_name()));
    assert_eq!(
        options,
        json!({"fur": fur, "eyes": eyes, "accessory": accessory, "keyboard": keyboard})
    );
    assert_eq!(
        options["accessory"][3],
        json!({"raw": "bowTie", "name": "Bow Tie"})
    );
    assert_eq!(options["fur"].as_array().unwrap().len(), 5);

    // The swatches' colors, for a calico cat with copper eyes on a silver keyboard.
    let theme = CatTheme {
        fur: FurColor::Calico,
        eyes: EyeColor::Copper,
        keyboard: KeyboardFinish::Silver,
        ..CatTheme::INK
    };
    let json = palette(&serde_json::to_string(&theme).unwrap()).expect("a palette");
    let p = theme.palette();
    let rgba = |c: catav_draw::color::RGBA| json!({"r": c.r, "g": c.g, "b": c.b, "a": c.a});
    assert_eq!(
        json,
        json!({
            "fur": rgba(p.fur),
            "patchA": rgba(p.patch_a),
            "patchB": rgba(p.patch_b),
            "iris": rgba(p.iris),
            "kbBody": rgba(p.kb_body),
        })
    );
}

#[test]
fn load_migrates_legacy_keys() {
    // A 1.0.0 person: some keys already moved, the rest only under their pre-phase-8 names.
    let snapshot = json!({
        "catav.sleepDelay": 300,
        "catav.sleep.fallAsleepAfter": 600,
        "catav.bedtimeEnabled": false,
        "catav.bedtimeStart": 1320,
        "catav.bedtimeEnd": 420,
        "catav.reactionsEnabled": 0,
        "catav.breakRemindersEnabled": true,
        "catav.breakInterval": 2700,
        "catav.purrEnabled": true,
        "catav.purrVolume": true,
        "catav.popcornWhileWatching": false,
        "catav.popcorn.on": true,
        "catav.christmas.on": false,
        "catav.nightEyes.latitude": 50.4,
        "catav.size": 2,
        "other.key": true,
    });
    let reply = load(&snapshot.to_string()).expect("a reply");

    // The core on the same values is the oracle.
    let mut storage = MemoryStorage::new();
    for (k, v) in snapshot.as_object().unwrap() {
        match v {
            Value::Bool(b) => storage.set_bool(k, *b),
            n => storage.set_number(k, n.as_f64().unwrap()),
        }
    }
    ModuleSettingsStore::migrate_legacy_keys(&mut storage);
    let core = BehaviorCatalog::standard();
    let expected = ModuleSettingsStore::load(&storage, core.modules());
    assert_eq!(
        entries(&reply["settings"]),
        entries(&serde_json::from_str(&settings_json(&expected)).unwrap())
    );

    // Copied once, only where the module key is absent; the old keys stay; a number reads as a
    // switch and a switch as a number, as UserDefaults reads them.
    assert_eq!(
        reply["writes"],
        json!({
            "catav.sleep.bedtime": false,
            "catav.sleep.bedtimeStart": 1320.0,
            "catav.sleep.bedtimeEnd": 420.0,
            "catav.reactions.on": false,
            "catav.breakReminders.on": true,
            "catav.breakReminders.every": 2700.0,
            "catav.petting.purr": true,
            "catav.petting.purrVolume": 1.0,
        })
    );
    assert_eq!(reply["removes"], json!([]));
    let settings = &reply["settings"];
    assert_eq!(settings["sleep.fallAsleepAfter"], json!(600.0));
    assert_eq!(settings["popcorn"], true);
    assert_eq!(settings["christmas"], false);
    assert_eq!(settings["reactions"], false);
    assert_eq!(settings["nightEyes.latitude"], json!(50.4));
    assert!(settings.get("size").is_none());

    // Loaded twice, nothing more to copy.
    let mut after = snapshot.as_object().unwrap().clone();
    for (k, v) in reply["writes"].as_object().unwrap() {
        after.insert(k.clone(), v.clone());
    }
    let again = load(&Value::Object(after).to_string()).unwrap();
    assert_eq!(again["writes"], json!({}));
    assert_eq!(again["settings"], reply["settings"]);

    // Nothing stored: everything at its default.
    assert_eq!(
        load("{}").unwrap(),
        json!({"settings": {}, "writes": {}, "removes": []})
    );

    // A stored number the core would refuse (beyond ±1e9) reads as unset.
    let huge = load(r#"{"catav.sleep.fallAsleepAfter":5e9,"catav.bedtimeStart":-2e9}"#).unwrap();
    assert_eq!(huge, json!({"settings": {}, "writes": {}, "removes": []}));
}

#[test]
fn save_writes_every_module_key() {
    let settings = every_key_changed();
    let reply = save(&settings_json(&settings)).expect("a reply");
    let writes = reply["writes"].as_object().unwrap();

    // The core's store on the same settings is the oracle.
    let mut storage = MemoryStorage::new();
    let core = BehaviorCatalog::standard();
    ModuleSettingsStore::save(&settings, &mut storage, core.modules());

    // A switch under catav.<module>.on, an option under catav.<module>.<name>, a place's
    // coordinates beside it: every module key.
    let mut keys = vec![];
    for module in core.settings_order() {
        keys.push(ModuleSettingsStore::switch_key(module.id()));
        for spec in module.settings() {
            keys.push(ModuleSettingsStore::option_key(&spec.storage_key));
            if let SettingKind::Location {
                latitude,
                longitude,
            } = spec.kind
            {
                keys.push(ModuleSettingsStore::option_key(&latitude.storage_key()));
                keys.push(ModuleSettingsStore::option_key(&longitude.storage_key()));
            }
        }
    }
    keys.sort();
    let mut written: Vec<String> = writes.keys().cloned().collect();
    written.sort();
    assert_eq!(written, keys);

    // Each value set, of its type, as the core's store writes it.
    for (key, v) in settings.entries() {
        let name = if key.contains('.') {
            ModuleSettingsStore::option_key(&key)
        } else {
            format!("catav.{key}.on")
        };
        assert_eq!(writes[&name], value(v), "{name}");
        assert!(storage.contains(&name), "{name}");
        match v {
            SettingValue::Bool(b) => assert_eq!(storage.bool(&name), b, "{name}"),
            SettingValue::Number(n) => assert_eq!(storage.number(&name), n, "{name}"),
        }
    }
    assert_eq!(writes["catav.breakReminders.on"], true);
    assert_eq!(writes["catav.sleep.on"], false);
    assert_eq!(writes["catav.sleep.bedtime"], false);
    assert_eq!(writes["catav.nightEyes.located"], true);
    assert_eq!(writes["catav.nightEyes.latitude"], json!(48.9));

    // What was written loads back as it was.
    let back = load(&reply["writes"].to_string()).unwrap();
    assert_eq!(back["writes"], json!({}));
    assert_eq!(
        entries(&back["settings"]),
        entries(&serde_json::from_str(&settings_json(&settings)).unwrap())
    );

    // Only what was set is written.
    assert_eq!(save("{}").unwrap(), json!({"writes": {}}));
    assert_eq!(
        save(r#"{"petting.purr":true}"#).unwrap(),
        json!({"writes": {"catav.petting.purr": true}})
    );
}

#[test]
fn senses_follow_settings() {
    // Every combination of the switches and modes the four senses read.
    let mut checked = 0;
    for backlight_on in [None, Some(false), Some(true)] {
        for mode in [None, Some(0.0), Some(1.0), Some(2.0)] {
            for popcorn in [None, Some(false), Some(true)] {
                for music in [None, Some(false), Some(true)] {
                    for battery in [None, Some(false), Some(true)] {
                        let mut s = ModuleSettings::new();
                        if let Some(on) = backlight_on {
                            s.set_on(ModuleID::KEYBOARD_BACKLIGHT, on);
                        }
                        if let Some(m) = mode {
                            s.set(KeyboardBacklightModule::MODE, m);
                        }
                        if let Some(on) = popcorn {
                            s.set_on(ModuleID::POPCORN, on);
                        }
                        if let Some(on) = music {
                            s.set_on(ModuleID::MUSIC, on);
                        }
                        if let Some(on) = battery {
                            s.set_on(ModuleID::BATTERY, on);
                        }
                        let json = settings_json(&s);
                        assert_eq!(
                            wanted(&json).unwrap(),
                            json!({
                                "backlight": KeyboardBacklightModule::wants_readings(&s),
                                "video": VideoSense::wanted(&s),
                                "battery": s.is_on(&BatteryModule),
                                "music": s.is_on(&MusicModule),
                            }),
                            "{json}"
                        );
                        checked += 1;
                    }
                }
            }
        }
    }
    assert_eq!(checked, 324);
    assert_eq!(
        wanted("{}").unwrap(),
        json!({"backlight": true, "video": true, "battery": true, "music": true})
    );
    assert_eq!(
        wanted(r#"{"popcorn":false,"keyboardBacklight.mode":1}"#).unwrap(),
        json!({"backlight": false, "video": true, "battery": true, "music": true})
    );

    // A backlight reading is sent when it appears, disappears or moves more than 1 %.
    let levels = [0.0, 0.5, 0.505, 0.52, 1.0];
    for old_state in 0..=2u8 {
        for &old in &levels {
            for new_present in [false, true] {
                for &new in &levels {
                    let old_reading = match old_state {
                        0 => None,
                        1 => Some(None),
                        _ => Some(Some(old)),
                    };
                    assert_eq!(
                        catav_backlight_should_report(old_state, old, new_present, new),
                        KeyboardBacklightModule::should_report(
                            old_reading,
                            new_present.then_some(new)
                        ),
                        "{old_state} {old} {new_present} {new}"
                    );
                }
            }
        }
    }
    assert!(catav_backlight_should_report(0, 0.0, false, 0.0));
    assert!(!catav_backlight_should_report(1, 0.0, false, 0.0));
    assert!(!catav_backlight_should_report(2, 0.5, true, 0.505));
    assert!(catav_backlight_should_report(2, 0.5, false, 0.0));

    // Which kinds of apps play sound, Catav itself left out.
    let processes = r#"[
        {"bundleID":"com.spotify.client","output":true,"input":false},
        {"bundleID":"com.apple.WebKit.GPU.helper","output":false,"input":false},
        {"bundleID":"us.zoom.xos","output":false,"input":true},
        {"bundleID":"app.catav.Catav","output":true,"input":true}
    ]"#;
    let expected = AudioActivity::classify(
        &[
            ("com.spotify.client", true, false),
            ("com.apple.WebKit.GPU.helper", false, false),
            ("us.zoom.xos", false, true),
            ("app.catav.Catav", true, true),
        ],
        "app.catav.Catav",
    );
    let activity = |a: AudioActivity| json!({"musicApp": a.music_app, "browser": a.browser, "microphone": a.microphone});
    assert_eq!(
        classify(processes, "app.catav.Catav").unwrap(),
        activity(expected)
    );
    assert_eq!(
        classify(processes, "app.catav.Catav").unwrap(),
        json!({"musicApp": true, "browser": false, "microphone": true})
    );
    assert_eq!(
        classify(processes, "us.zoom.xos").unwrap(),
        json!({"musicApp": true, "browser": false, "microphone": true})
    );
    assert_eq!(
        classify(
            r#"[{"bundleID":"com.apple.Safari","output":true,"input":false}]"#,
            ""
        )
        .unwrap(),
        json!({"musicApp": false, "browser": true, "microphone": false})
    );
    assert_eq!(classify("[]", "").unwrap(), activity(AudioActivity::NONE));

    // Bedtime: Sleep and Bedtime on, inside From–To, which may wrap past midnight.
    let cases = [
        "{}",
        r#"{"sleep":false}"#,
        r#"{"sleep.bedtime":false}"#,
        r#"{"sleep.bedtimeStart":540,"sleep.bedtimeEnd":1020}"#,
        r#"{"sleep.bedtimeStart":600,"sleep.bedtimeEnd":600}"#,
        r#"{"sleep.bedtimeStart":0,"sleep.bedtimeEnd":1440}"#,
        r#"{"sleep.bedtimeStart":90.7,"sleep.bedtimeEnd":30.2}"#,
    ];
    for json in cases {
        let settings = settings_from(json);
        for minute in (-5..1450).step_by(5).chain([i32::MIN, i32::MAX]) {
            assert_eq!(
                is_bedtime(json, minute),
                SleepModule::is_bedtime(&settings, i64::from(minute)),
                "{json} {minute}"
            );
        }
    }
    assert!(is_bedtime("{}", 23 * 60));
    assert!(is_bedtime("{}", 5 * 60 + 59));
    assert!(!is_bedtime("{}", 6 * 60));
    assert!(!is_bedtime(r#"{"sleep":false}"#, 23 * 60));
}

/// `Settings` JSON as the core's `ModuleSettings`, by the catalog's keys.
fn settings_from(json: &str) -> ModuleSettings {
    let core = BehaviorCatalog::standard();
    let mut s = ModuleSettings::new();
    let map: Map<String, Value> = serde_json::from_str(json).unwrap();
    for (key, v) in map {
        if let Some(module) = core.modules().iter().find(|m| m.id().name() == key) {
            s.set_on(module.id(), v.as_bool().unwrap());
            continue;
        }
        let spec = core
            .modules()
            .iter()
            .flat_map(|m| m.settings())
            .find(|s| s.storage_key == key)
            .unwrap();
        let v = match v {
            Value::Bool(b) => SettingValue::Bool(b),
            n => SettingValue::Number(n.as_f64().unwrap()),
        };
        s.set_spec(&spec, v);
    }
    s
}

#[test]
fn bad_input_is_refused() {
    let bad_settings = [
        "",
        "{",
        "[]",
        "null",
        "7",
        r#"{"bogus.key":true}"#,
        r#"{"noSuchModule":true}"#,
        r#"{"core":false}"#,
        r#"{"sleep":3}"#,
        r#"{"sleep.fallAsleepAfter":true}"#,
        r#"{"sleep.bedtime":7}"#,
        r#"{"sleep.fallAsleepAfter":"10"}"#,
        r#"{"sleep.fallAsleepAfter":null}"#,
        r#"{"sleep.fallAsleepAfter":1e999}"#,
        r#"{"routines.often":2e9}"#,
        r#"{"nightEyes.latitude":-1e10}"#,
    ];
    let not_utf8 = CString::new(vec![b'{', 0xFF, 0xFE, b'}']).unwrap();
    for s in bad_settings {
        let p = c(s);
        unsafe {
            assert!(catav_settings_save(p.as_ptr()).is_null(), "saved {s}");
            assert!(!catav_is_bedtime(p.as_ptr(), 23 * 60), "bedtime {s}");
            assert!(catav_senses_wanted(p.as_ptr()).is_null(), "senses {s}");
        }
    }
    for p in [ptr::null(), not_utf8.as_ptr()] {
        unsafe {
            assert!(catav_settings_save(p).is_null());
            assert!(!catav_is_bedtime(p, 23 * 60));
            assert!(catav_senses_wanted(p).is_null());
            assert!(catav_settings_load(p).is_null());
            assert!(catav_theme_palette_json(p).is_null());
            assert!(catav_audio_classify(p, c("").as_ptr()).is_null());
            assert!(catav_audio_classify(c("[]").as_ptr(), p).is_null());
        }
    }

    // A snapshot holds only switches and numbers, by key.
    for s in [
        "",
        "{",
        "[]",
        "null",
        r#"{"catav.size":"large"}"#,
        r#"{"catav.anchor":{"x":1}}"#,
        r#"{"catav.sleep.bedtime":null}"#,
        r#"{"catav.sleepDelay":1e999}"#,
    ] {
        assert!(load(s).is_none(), "loaded {s}");
    }

    // A theme: every key, each a known option.
    let ink = serde_json::to_string(&CatTheme::INK).unwrap();
    assert!(palette(&ink).is_some());
    for s in [
        "{}",
        &ink.replace("\"ink\"", "\"tabby\""),
        &ink.replace("\"increaseContrast\":false", "\"increaseContrast\":0"),
        &ink.replace(",\"increaseContrast\":false", ""),
    ] {
        assert!(palette(s).is_none(), "painted {s}");
    }

    // Processes: bundle identifier, output and input, each of its type.
    for s in [
        "{}",
        "[1]",
        r#"[{"bundleID":"x","output":true}]"#,
        r#"[{"bundleID":7,"output":true,"input":false}]"#,
        r#"[{"bundleID":"x","output":"yes","input":false}]"#,
    ] {
        assert!(classify(s, "").is_none(), "classified {s}");
    }

    // A backlight state that isn't one, or a reading that isn't a number.
    for state in [3u8, 255] {
        assert!(!catav_backlight_should_report(state, 0.5, true, 0.9));
    }
    assert!(!catav_backlight_should_report(2, f64::NAN, true, 0.5));
    assert!(!catav_backlight_should_report(1, 0.0, true, f64::INFINITY));
    assert!(!catav_backlight_should_report(0, 0.0, true, f64::NAN));
    assert!(!catav_backlight_should_report(2, f64::NAN, false, 0.0));
    // A number that isn't read may be anything.
    assert!(catav_backlight_should_report(1, f64::NAN, true, 0.5));
    assert!(!catav_backlight_should_report(1, 0.0, false, f64::NAN));
}
