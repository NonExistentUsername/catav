//! The gallery's looks: the palette each of `catav_snap::scenarios::gallery_themes()` resolves
//! to, held to `catav-ffi/tests/fixtures/answers/palettes.json`. Every `CatPalette` field is
//! written by its name (colors as `{"r","g","b","a"}`, the three flags as booleans), so a color
//! that moves shows here whichever crate the palette comes from. It lives in catav-snap because
//! the gallery's themes are catav-snap's.
//!
//! **Re-recording:** `CATAV_RECORD_ANSWERS=1 cargo test -p catav-snap --test gallery` writes the
//! palettes as they are now; that is legitimate only for a change meant to alter a color.
//! Like the golden traces' exact comparison it runs on macOS only.
//!
//! It also holds what each look draws: the `idle` scene's frames 01, 03, 05 and 07 (captured at
//! 0.5, 1.5, 2.5 and 3.5 s) of every gallery look, at 140 pt and drawn as `regression.rs` draws
//! them, hashed the same way and held to `tests/gallery_hashes.txt`.
//!
//! **Re-recording the hashes:** `CATAV_RECORD_SNAPS=1 cargo test -p catav-snap --test gallery
//! every_gallery_look` writes what is drawn now; legitimate only when pixels are meant to move
//! and `make ca-parity THEMES=gallery` still passes.
#![cfg(target_os = "macos")]

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_draw::color::RGBA;
use catav_draw::renderer::RenderOptions;
use catav_draw::theme::CatPalette;
use catav_snap::scenarios::{self, gallery_themes, theme_arg};
use catav_snap::snap::{self, Frame, Snapshot};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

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

const OPTIONS: RenderOptions = RenderOptions {
    on_screen: false,
    text: false,
    core_animation: false,
};

const SIZE: f64 = 140.0;

/// The `idle` frames held, by their number in the scene's run.
const FRAMES: [usize; 4] = [1, 3, 5, 7];

fn hashes_file() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/gallery_hashes.txt").to_string()
}

/// FNV-1a (64-bit) over the frame's size and premultiplied pixels; the same function as
/// `regression.rs`' `hash`, copied so the two files' hashes are comparable.
fn hash(frame: &Frame) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let size = [frame.image.width(), frame.image.height()];
    for b in size
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .chain(frame.image.data().iter().copied())
    {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Each gallery look's held frames, in gallery order, keyed `"<theme_arg> idle-NN"`.
fn render_gallery() -> Vec<(String, u64)> {
    let catalog = BehaviorCatalog::standard();
    let idle = scenarios::named("idle", &catalog).unwrap();
    let mut out = vec![];
    for (_, theme) in gallery_themes() {
        let frames = snap::run_scenario_with(
            &idle,
            theme,
            &catalog,
            Snapshot::new(SIZE).unwrap(),
            OPTIONS,
        );
        for n in FRAMES {
            out.push((
                format!("{} idle-{n:02}", theme_arg(&theme)),
                hash(&frames[n - 1]),
            ));
        }
    }
    out
}

fn read_hashes(text: &str) -> BTreeMap<String, u64> {
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (name, h) = l.rsplit_once(' ').unwrap();
            (name.to_string(), u64::from_str_radix(h.trim(), 16).unwrap())
        })
        .collect()
}

#[test]
fn every_gallery_look_is_drawn_as_recorded() {
    let now = render_gallery();
    assert_eq!(now.len(), 56, "14 looks, 4 frames each");
    if std::env::var("CATAV_RECORD_SNAPS").as_deref() == Ok("1") {
        let mut s = String::from(
            "# The gallery's looks: FNV-1a of the idle scene's frames 01, 03, 05 and 07 at 140 pt, drawn\n\
             # for parity without text. Held by tests/gallery.rs; re-recorded with CATAV_RECORD_SNAPS=1\n\
             # only when pixels are meant to move and `make ca-parity THEMES=gallery` passes.\n",
        );
        for (name, h) in &now {
            s.push_str(&format!("{name} {h:016x}\n"));
        }
        std::fs::write(hashes_file(), s).unwrap();
        return;
    }
    let text = std::fs::read_to_string(hashes_file())
        .unwrap_or_else(|e| panic!("can't read {}: {e}", hashes_file()));
    let recorded = read_hashes(&text);
    let now: BTreeMap<String, u64> = now.into_iter().collect();
    let mut changed = vec![];
    for (name, h) in &now {
        match recorded.get(name) {
            Some(r) if r == h => {}
            Some(_) => changed.push(format!("{name}: pixels changed")),
            None => changed.push(format!("{name}: not recorded")),
        }
    }
    for name in recorded.keys().filter(|n| !now.contains_key(*n)) {
        changed.push(format!("{name}: recorded but no longer drawn"));
    }
    assert!(
        changed.is_empty(),
        "{} of {} gallery frames differ from tests/gallery_hashes.txt (first: {:?}). If the change \
         is meant to move pixels and `make ca-parity THEMES=gallery` passes, re-record with \
         CATAV_RECORD_SNAPS=1 (see this file's doc); otherwise find what moved them.",
        changed.len(),
        now.len(),
        &changed[..changed.len().min(8)]
    );
}

/// The ink look is the snapshot hashes' theme, so its gallery frames are those very frames.
#[test]
fn the_ink_look_draws_as_the_snapshot_hashes() {
    let gallery = read_hashes(&std::fs::read_to_string(hashes_file()).unwrap());
    let snaps = read_hashes(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/snap_hashes.txt"
        ))
        .unwrap(),
    );
    for n in FRAMES {
        let frame = format!("idle-{n:02}");
        let ink = gallery
            .get(&format!("ink:gold:none:spaceGray {frame}"))
            .unwrap_or_else(|| panic!("the ink look's {frame} is not recorded"));
        assert_eq!(Some(ink), snaps.get(&frame), "{frame}");
    }
}
