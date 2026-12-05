//! The app's own preferences (`Catav/App/AppSettings.swift`): its `catav.*` keys and defaults,
//! key pop-ups off by default on the desktop (spec's password-field ruling), on on the Mac.

use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::geom::Vector;
use catav_core::input::key_event::ModifierSet;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::placement::{CornerAnchor, ScreenCorner};
use catav_draw::theme::{CatTheme, FurColor};
use catav_shell::prefs::{AppPrefs, CatSize};
use catav_shell::shortcut::Shortcut;
use serde_json::{Value, json};

#[test]
fn defaults_are_appsettings_with_popups_off_on_the_desktop() {
    let d = AppPrefs::desktop();
    assert_eq!(d, AppPrefs::default());
    assert_eq!(d.size, CatSize::Large, "the desktop's cat is Large");
    assert_eq!(d.display_id, None);
    assert_eq!(d.anchor, None);
    assert!(!d.hide_in_full_screen);
    assert!(!d.hide_from_capture);
    assert!(!d.show_key_popups, "off by default on Windows and Linux");
    assert_eq!(d.theme, CatTheme::INK);
    assert!(!d.mirroring_paused);
    assert!(d.cat_visible);
    assert!(!d.onboarding_done);

    let mac = AppPrefs::mac();
    assert!(mac.show_key_popups);
    assert_eq!(mac.size, CatSize::Medium);
    assert_eq!(
        AppPrefs {
            size: CatSize::Large,
            show_key_popups: false,
            ..mac
        },
        d
    );
}

#[test]
fn sizes_are_catsizes() {
    assert_eq!(
        CatSize::ALL,
        [CatSize::Small, CatSize::Medium, CatSize::Large]
    );
    let dims: Vec<(f64, f64)> = CatSize::ALL
        .iter()
        .map(|s| (s.width(), s.height()))
        .collect();
    assert_eq!(dims, [(140.0, 120.0), (180.0, 155.0), (240.0, 206.0)]);
    let raw: Vec<&str> = CatSize::ALL.iter().map(|s| s.raw_value()).collect();
    assert_eq!(raw, ["small", "medium", "large"]);
    assert_eq!(CatSize::Large.title(), "Large");
}

#[test]
fn prefs_round_trip_under_their_keys() {
    let prefs = AppPrefs {
        size: CatSize::Large,
        display_id: Some(4_000_000_000),
        anchor: Some(CornerAnchor {
            display_id: 7,
            corner: ScreenCorner::BottomLeft,
            offset: Vector::new(16.0, 24.5),
        }),
        hide_in_full_screen: true,
        hide_from_capture: true,
        show_key_popups: true,
        theme: CatTheme {
            fur: FurColor::ALL[1],
            ..CatTheme::INK
        },
        mirroring_paused: true,
        cat_visible: false,
        onboarding_done: true,
        iso_keyboard: true,
        hide_shortcut: Some(Shortcut {
            modifiers: ModifierSet::CONTROL | ModifierSet::SHIFT,
            code: KeyCode::F5,
        }),
    };
    let text = prefs.to_json();
    let v: Value = serde_json::from_str(&text).unwrap();
    let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        [
            "catav.anchor",
            "catav.catVisible",
            "catav.displayID",
            "catav.hideFromCapture",
            "catav.hideInFullScreen",
            "catav.hideShortcut",
            "catav.isoKeyboard",
            "catav.mirroringPaused",
            "catav.onboardingDone",
            "catav.showKeyPopups",
            "catav.size",
            "catav.theme",
        ]
    );
    assert_eq!(v["catav.size"], "large");
    assert_eq!(v["catav.anchor"]["displayID"], 7);
    assert_eq!(AppPrefs::from_json(&text, AppPrefs::desktop()), prefs);
    assert_eq!(serde_json::from_str::<AppPrefs>(&text).unwrap(), prefs);

    // Unset optionals are left out, as AppSettings removes their keys.
    let v: Value = serde_json::from_str(&AppPrefs::desktop().to_json()).unwrap();
    assert!(v.get("catav.anchor").is_none() && v.get("catav.displayID").is_none());
}

/// AppSettings reads each key on its own: a missing key, or a value of the wrong type, is that
/// key's default (`as? Bool ?? d`, an unknown size is medium, a theme that doesn't decode is Ink).
#[test]
fn each_key_falls_back_to_its_default() {
    let text = json!({
        "catav.size": "huge",
        "catav.displayID": -1,
        "catav.anchor": {"displayID": 1},
        "catav.hideInFullScreen": 1,
        "catav.showKeyPopups": true,
        "catav.theme": {"fur": "plaid"},
        "catav.catVisible": "yes",
        "catav.onboardingDone": true,
        "catav.somethingElse": 3,
    })
    .to_string();
    let p = AppPrefs::from_json(&text, AppPrefs::desktop());
    assert_eq!(
        p,
        AppPrefs {
            show_key_popups: true,
            onboarding_done: true,
            ..AppPrefs::desktop()
        }
    );
    assert_eq!(
        AppPrefs::from_json("not json", AppPrefs::mac()),
        AppPrefs::mac()
    );
    assert_eq!(
        AppPrefs::from_json("[1]", AppPrefs::desktop()),
        AppPrefs::desktop()
    );
    let empty: AppPrefs = serde_json::from_str("{}").unwrap();
    assert_eq!(empty, AppPrefs::desktop());
}

/// `AppSettings.brainConfig`: the module settings and the mirroring pause, and the platform's
/// shortcut modifier (⌘ on the Mac, Ctrl on the desktop).
#[test]
fn brain_config_takes_the_modules_and_the_mirroring_pause() {
    use catav_core::input::key_event::ModifierSet;
    use catav_core::platform::Platform;
    let mut modules = ModuleSettings::new();
    modules.set_on(catav_core::behavior::module::ModuleID::SLEEP, false);
    let prefs = AppPrefs {
        mirroring_paused: true,
        ..AppPrefs::desktop()
    };
    let config = prefs.brain_config(modules.clone(), Platform::Desktop);
    assert_eq!(config.modules, modules);
    assert!(config.mirroring_paused);
    assert_eq!(config.shortcut_modifier, ModifierSet::CONTROL);
    let mac = AppPrefs::mac().brain_config(modules, Platform::Mac);
    assert_eq!(mac.shortcut_modifier, ModifierSet::COMMAND);
}

/// A hand-edited `catav.anchor` with an offset that isn't a number the shells take (beyond ±1e9,
/// `bounds::bounded`) reads as no anchor, so the cat goes to its default corner; an offset
/// within the bounds is kept as written. (JSON has no NaN or infinity; 1e300 parses.)
#[test]
fn anchor_offset_is_bounded() {
    let read = |offset: Value| {
        let text = json!({
            "catav.anchor": {"displayID": 3, "corner": "topLeft", "offset": offset},
            "catav.displayID": 3,
        })
        .to_string();
        AppPrefs::from_json(&text, AppPrefs::desktop())
    };
    let kept = read(json!([40.5, -12.0]));
    assert_eq!(
        kept.anchor,
        Some(CornerAnchor {
            display_id: 3,
            corner: ScreenCorner::TopLeft,
            offset: Vector::new(40.5, -12.0),
        })
    );
    assert_eq!(kept.display_id, Some(3));
    for offset in [
        json!([1e300, 5.0]),
        json!([5.0, -1e300]),
        json!([1.0e9 + 1.0, 0.0]),
    ] {
        let p = read(offset.clone());
        assert_eq!(p.anchor, None, "{offset}");
        assert_eq!(p.display_id, Some(3), "the display is its own key");
    }
    assert_eq!(
        read(json!([1.0e9, -1.0e9])).anchor.map(|a| a.offset),
        Some(Vector::new(1.0e9, -1.0e9))
    );
}
