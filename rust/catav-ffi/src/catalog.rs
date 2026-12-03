//! The catalog and the theme as Settings and the menu read them, with no cat (the contract's
//! "Catalog and theme"): the features in Settings › Behavior's order with their options and
//! previews, each mode's status line, and the look's options and swatch colors. The shell keeps
//! these as plain values (`BehaviorCatalog.standard`, `CatTheme`): the core's types hold closures
//! and `&'static str`s that can't cross.

use crate::{json, owned_c_string, utf8};
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::modes::mode_traits::StatusText;
use catav_core::behavior::module::BehaviorModule;
use catav_core::behavior::module_settings::{SettingKind, SettingSpec};
use catav_core::modules::sleep::sleep_module::SleepModule;
use catav_draw::color::RGBA;
use serde_json::{Map, Value, json};
use std::ffi::c_char;
use std::ptr;

/// The standard catalog for Settings and the menu (the caller frees it):
/// `{"modules":[Module…],"statusText":{"<mode>":"…"},"sleepDelay":number}`.
///
/// - `modules` are the switchable features in `settings_order()`, each `{"id","title","summary",
///   "switchable","enabledByDefault","settings":[Spec…],"previews":[{"id","title","when"}…]}`;
/// - `statusText` is every mode's status line (its own or inherited); a mode the tree doesn't
///   know shows the root's, `"cat"`;
/// - `sleepDelay` is Sleep's "Fall asleep after" default in seconds (`BrainConfig.sleepDelay`).
#[unsafe(no_mangle)]
pub extern "C" fn catav_catalog_json() -> *mut c_char {
    owned_c_string(&catalog(&BehaviorCatalog::standard()).to_string())
}

fn catalog(catalog: &BehaviorCatalog) -> Value {
    let modules: Vec<Value> = catalog
        .settings_order()
        .iter()
        .map(|m| module(m.as_ref()))
        .collect();
    let modes = catalog.modes();
    let status: Map<String, Value> = modes
        .specs()
        .iter()
        .map(|spec| {
            let text = modes.resolved(spec.id).get::<StatusText>().text;
            (spec.id.name().to_string(), Value::from(text))
        })
        .collect();
    json!({
        "modules": modules,
        "statusText": status,
        "sleepDelay": SleepModule::FALL_ASLEEP_AFTER.default_value,
    })
}

fn module(m: &dyn BehaviorModule) -> Value {
    let settings: Vec<Value> = m.settings().iter().map(spec).collect();
    let previews: Vec<Value> = m
        .previews()
        .iter()
        .map(|p| json!({"id": p.id, "title": p.title, "when": p.when}))
        .collect();
    json!({
        "id": m.id().name(),
        "title": m.title(),
        "summary": m.summary(),
        "switchable": m.switchable(),
        "enabledByDefault": m.enabled_by_default(),
        "settings": settings,
        "previews": previews,
    })
}

/// `Spec`: `{"storageKey","title","footnote"?,"kind","default","shownWhen"?,
/// "shownWhenEquals"?:[name,value]}`. `shownWhen` and `shownWhenEquals` name an option of the
/// same module (`SettingSpec::name`).
fn spec(spec: &SettingSpec) -> Value {
    let mut o = Map::new();
    o.insert("storageKey".into(), Value::from(spec.storage_key.as_str()));
    o.insert("title".into(), Value::from(spec.title));
    if let Some(footnote) = spec.footnote {
        o.insert("footnote".into(), Value::from(footnote));
    }
    o.insert("kind".into(), kind(&spec.kind));
    o.insert("default".into(), json::setting_value(spec.default_value));
    if let Some(name) = spec.shown_when {
        o.insert("shownWhen".into(), Value::from(name));
    }
    if let Some((name, value)) = spec.shown_when_equals {
        o.insert("shownWhenEquals".into(), json!([name, value]));
    }
    Value::Object(o)
}

/// `{"toggle":{}}` | `{"choice":[[title,value]…]}` | `{"slider":[min,max]}` |
/// `{"timeOfDay":{}}` | `{"location":{"latitude":key,"longitude":key}}` (storage keys).
fn kind(kind: &SettingKind) -> Value {
    match kind {
        SettingKind::Toggle => json!({"toggle": {}}),
        SettingKind::Choice(choices) => {
            let choices: Vec<Value> = choices.iter().map(|(t, v)| json!([t, v])).collect();
            json!({ "choice": choices })
        }
        SettingKind::Slider(range) => json!({"slider": [range.start(), range.end()]}),
        SettingKind::TimeOfDay => json!({"timeOfDay": {}}),
        SettingKind::Location {
            latitude,
            longitude,
        } => json!({"location": {
            "latitude": latitude.storage_key(),
            "longitude": longitude.storage_key(),
        }}),
    }
}

/// Every look option in Settings' order, as `{"fur","eyes","accessory","keyboard"}`, each a list
/// of `{"raw","name"}`: the `Theme` JSON's value and the name Settings shows. The caller frees it.
#[unsafe(no_mangle)]
pub extern "C" fn catav_theme_options_json() -> *mut c_char {
    use catav_draw::theme::{Accessory, EyeColor, FurColor, KeyboardFinish};
    let option = |raw: &str, name: &str| json!({"raw": raw, "name": name});
    let options = json!({
        "fur": FurColor::ALL.map(|c| option(c.raw_value(), c.display_name())),
        "eyes": EyeColor::ALL.map(|c| option(c.raw_value(), c.display_name())),
        "accessory": Accessory::ALL.map(|c| option(c.raw_value(), c.display_name())),
        "keyboard": KeyboardFinish::ALL.map(|c| option(c.raw_value(), c.display_name())),
    });
    owned_c_string(&options.to_string())
}

/// The palette colors Settings' swatches show for a `Theme`, or NULL on bad JSON:
/// `{"fur","patchA","patchB","iris","kbBody"}`, each `{"r","g","b","a"}` (straight-alpha sRGB,
/// 0…1). The caller frees it.
///
/// # Safety
///
/// `theme_json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_theme_palette_json(theme_json: *const c_char) -> *mut c_char {
    // SAFETY: the caller's contract.
    let Some(theme) = unsafe { utf8(theme_json) }.and_then(json::theme) else {
        return ptr::null_mut();
    };
    let p = theme.palette();
    let rgba = |c: RGBA| json!({"r": c.r, "g": c.g, "b": c.b, "a": c.a});
    let colors = json!({
        "fur": rgba(p.fur),
        "patchA": rgba(p.patch_a),
        "patchB": rgba(p.patch_b),
        "iris": rgba(p.iris),
        "kbBody": rgba(p.kb_body),
    });
    owned_c_string(&colors.to_string())
}
