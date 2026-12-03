//! The keyboard's keys for the shell's keycap labelling (the contract's "Keyboard"): which keys a
//! layout has and what each is, and the US fallback labels. The tables are the core's; the shell
//! (`LayoutLabels`) translates the character keys through the active input source.

use crate::owned_c_string;
use catav_core::keyboard::key_code::{KeyRole, ModifierKind, Side};
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::keyboard::us_key_labels::USKeyLabels;
use serde_json::{Map, Value, json};
use std::ffi::c_char;
use std::ptr;

/// The keys of a layout (0 ANSI, 1 ISO, 2 JIS) and the US labels:
/// `{"keys":[{"code","role","symbol"}…],"usLabels":{"<code>":"label"}}`, keys in the geometry's
/// order. `role` is `"character"`, `"space"`, `"special"` or `"modifier:<kind>:<side>"` (kind
/// `shift`, `control`, `option`, `command`, `function` or `capsLock`; side `left` or `right`);
/// `symbol` is the key's fixed glyph or null. NULL for another layout; the caller frees it.
#[unsafe(no_mangle)]
pub extern "C" fn catav_keyboard_json(layout: u8) -> *mut c_char {
    let layout = match layout {
        0 => PhysicalLayout::Ansi,
        1 => PhysicalLayout::Iso,
        2 => PhysicalLayout::Jis,
        _ => return ptr::null_mut(),
    };
    let keys: Vec<Value> = KeyboardGeometry::make(layout)
        .keys
        .iter()
        .map(|k| json!({ "code": k.code.0, "role": role(k.role), "symbol": k.symbol }))
        .collect();
    let labels: Map<String, Value> = USKeyLabels::labels()
        .iter()
        .map(|(code, label)| (code.0.to_string(), Value::from(*label)))
        .collect();
    owned_c_string(&json!({ "keys": keys, "usLabels": labels }).to_string())
}

fn role(role: KeyRole) -> String {
    match role {
        KeyRole::Character => "character".into(),
        KeyRole::Space => "space".into(),
        KeyRole::Special => "special".into(),
        KeyRole::Modifier(kind, side) => {
            let kind = match kind {
                ModifierKind::Shift => "shift",
                ModifierKind::Control => "control",
                ModifierKind::Option => "option",
                ModifierKind::Command => "command",
                ModifierKind::Function => "function",
                ModifierKind::CapsLock => "capsLock",
            };
            let side = match side {
                Side::Left => "left",
                Side::Right => "right",
            };
            format!("modifier:{kind}:{side}")
        }
    }
}
