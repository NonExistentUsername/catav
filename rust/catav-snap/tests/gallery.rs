//! The gallery's looks: the palette each of `catav_snap::scenarios::gallery_themes()` resolves
//! to, held to `catav-ffi/tests/fixtures/answers/palettes.json`. Every `CatPalette` field is
//! written by its name (colors as `{"r","g","b","a"}`, the three flags as booleans), so a color
//! that moves shows here whichever crate the palette comes from. It lives in catav-snap because
//! the gallery's themes are catav-snap's.
//!
//! **Re-recording:** `CATAV_RECORD_ANSWERS=1 cargo test -p catav-snap --test gallery` writes the
//! palettes as they are now; that is legitimate only for a change meant to alter a color.
//! Like the golden traces' exact comparison it runs on macOS only.
#![cfg(target_os = "macos")]

use catav_draw::color::RGBA;
use catav_draw::theme::CatPalette;
use catav_snap::scenarios::{gallery_themes, theme_arg};
use serde_json::{Map, Value, json};

fn palettes_file() -> &'static str {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../catav-ffi/tests/fixtures/answers/palettes.json"
    )
}

fn color(c: RGBA) -> Value {
    json!({"r": c.r, "g": c.g, "b": c.b, "a": c.a})
}

/// Every field of the palette by its name; destructured whole so a new field fails to compile.
fn palette(p: &CatPalette) -> Value {
    let CatPalette {
        fur,
        fur_shade,
        ear_inner,
        muzzle,
        stripe,
        patch_a,
        patch_b,
        iris,
        pupil,
        glint,
        lid_line,
        nose,
        mouth,
        mouth_inside,
        tongue,
        whisker,
        toe,
        kb_body,
        kb_edge,
        kb_lip,
        kb_key,
        kb_key_edge,
        kb_label,
        key_down,
        key_down_label,
        popup_fill,
        popup_text,
        zzz,
        shadow,
        accessory_main,
        accessory_accent,
        arm_edge,
        raised_edge,
        chin_line,
        rim_top,
        rim_bottom,
        lid_edge,
        volume_light,
        volume_shade,
        has_muzzle,
        has_stripes,
        has_patches,
    } = *p;
    let colors = [
        ("fur", fur),
        ("fur_shade", fur_shade),
        ("ear_inner", ear_inner),
        ("muzzle", muzzle),
        ("stripe", stripe),
        ("patch_a", patch_a),
        ("patch_b", patch_b),
        ("iris", iris),
        ("pupil", pupil),
        ("glint", glint),
        ("lid_line", lid_line),
        ("nose", nose),
        ("mouth", mouth),
        ("mouth_inside", mouth_inside),
        ("tongue", tongue),
        ("whisker", whisker),
        ("toe", toe),
        ("kb_body", kb_body),
        ("kb_edge", kb_edge),
        ("kb_lip", kb_lip),
        ("kb_key", kb_key),
        ("kb_key_edge", kb_key_edge),
        ("kb_label", kb_label),
        ("key_down", key_down),
        ("key_down_label", key_down_label),
        ("popup_fill", popup_fill),
        ("popup_text", popup_text),
        ("zzz", zzz),
        ("shadow", shadow),
        ("accessory_main", accessory_main),
        ("accessory_accent", accessory_accent),
        ("arm_edge", arm_edge),
        ("raised_edge", raised_edge),
        ("chin_line", chin_line),
        ("rim_top", rim_top),
        ("rim_bottom", rim_bottom),
        ("lid_edge", lid_edge),
        ("volume_light", volume_light),
        ("volume_shade", volume_shade),
    ];
    let mut out = Map::new();
    for (name, c) in colors {
        out.insert(name.to_string(), color(c));
    }
    out.insert("has_muzzle".to_string(), json!(has_muzzle));
    out.insert("has_stripes".to_string(), json!(has_stripes));
    out.insert("has_patches".to_string(), json!(has_patches));
    Value::Object(out)
}

#[test]
fn every_gallery_palette_is_as_recorded() {
    let looks: Vec<Value> = gallery_themes()
        .iter()
        .map(|(_, theme)| json!({"look": theme_arg(theme), "palette": palette(&theme.palette())}))
        .collect();
    let now = serde_json::to_string_pretty(&looks).unwrap() + "\n";
    if std::env::var("CATAV_RECORD_ANSWERS").as_deref() == Ok("1") {
        std::fs::write(palettes_file(), now).unwrap();
        return;
    }
    let recorded = std::fs::read_to_string(palettes_file())
        .unwrap_or_else(|e| panic!("can't read {}: {e}", palettes_file()));
    assert!(
        recorded == now,
        "a gallery palette differs from palettes.json (CATAV_RECORD_ANSWERS=1 writes it again, \
         only for a change meant to alter a color)"
    );
}
