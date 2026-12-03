//! `catav_keyboard_json` through the C ABI: the keys and US labels the shell's keycap labelling
//! reads, against the core's `KeyboardGeometry::make` and `USKeyLabels::labels()`.

use catav_core::keyboard::key_code::{KeyRole, ModifierKind, Side};
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::keyboard::us_key_labels::USKeyLabels;
use catav_ffi::*;
use serde_json::Value;
use std::ffi::CStr;

fn keyboard(layout: u8) -> Option<Value> {
    let p = catav_keyboard_json(layout);
    if p.is_null() {
        return None;
    }
    let text = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_owned();
    unsafe { catav_string_free(p) };
    Some(serde_json::from_str(&text).unwrap())
}

fn role_name(role: KeyRole) -> String {
    match role {
        KeyRole::Character => "character".into(),
        KeyRole::Space => "space".into(),
        KeyRole::Special => "special".into(),
        KeyRole::Modifier(k, s) => format!(
            "modifier:{}:{}",
            match k {
                ModifierKind::Shift => "shift",
                ModifierKind::Control => "control",
                ModifierKind::Option => "option",
                ModifierKind::Command => "command",
                ModifierKind::Function => "function",
                ModifierKind::CapsLock => "capsLock",
            },
            if s == Side::Left { "left" } else { "right" }
        ),
    }
}

#[test]
fn every_layout_matches_the_core() {
    for (n, layout) in [
        (0, PhysicalLayout::Ansi),
        (1, PhysicalLayout::Iso),
        (2, PhysicalLayout::Jis),
    ] {
        let got = keyboard(n).expect("layout");
        let geometry = KeyboardGeometry::make(layout);
        let keys = got["keys"].as_array().unwrap();
        assert_eq!(keys.len(), geometry.keys.len(), "layout {n}");
        for (k, cap) in keys.iter().zip(&geometry.keys) {
            assert_eq!(k["code"].as_u64(), Some(cap.code.0 as u64));
            assert_eq!(k["role"].as_str(), Some(role_name(cap.role).as_str()));
            assert_eq!(k["symbol"].as_str(), cap.symbol, "key {}", cap.code.0);
        }
        let labels = got["usLabels"].as_object().unwrap();
        assert_eq!(labels.len(), USKeyLabels::labels().len());
        for (code, label) in USKeyLabels::labels() {
            assert_eq!(labels[&code.0.to_string()].as_str(), Some(*label));
        }
    }
}

#[test]
fn another_layout_gives_null() {
    for n in [3u8, 7, 255] {
        assert!(keyboard(n).is_none(), "layout {n}");
    }
}
