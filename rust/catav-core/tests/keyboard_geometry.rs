use catav_core::geom::Point;
use catav_core::keyboard::key_code::{KeyCode, KeyRole, ModifierKind, Side};
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use std::collections::{HashMap, HashSet};

fn ansi() -> KeyboardGeometry {
    KeyboardGeometry::make(PhysicalLayout::Ansi)
}
fn iso() -> KeyboardGeometry {
    KeyboardGeometry::make(PhysicalLayout::Iso)
}
fn jis() -> KeyboardGeometry {
    KeyboardGeometry::make(PhysicalLayout::Jis)
}

fn row_widths(g: &KeyboardGeometry) -> Vec<f64> {
    // Group keys by the row their top edge sits in; tall keys count in their top row.
    let mut rows: HashMap<i64, f64> = HashMap::new();
    for key in &g.keys {
        let row = ((key.rect.min_y() - KeyboardGeometry::ROW_ORIGIN) / KeyboardGeometry::ROW_PITCH)
            .round() as i64;
        if key.rect.height() < 0.9 {
            continue; // stacked half-height arrows counted via their column
        }
        *rows.entry(row).or_insert(0.0) += key.rect.width();
    }
    // the up/down column is one unit wide in the bottom row
    *rows.entry(4).or_insert(0.0) += 1.0;
    (0..5)
        .map(|r| rows.get(&r).copied().unwrap_or(0.0))
        .collect()
}

#[test]
fn ansi_rows_are_equal_width() {
    let ansi = ansi();
    for w in row_widths(&ansi) {
        assert!((w - 14.5).abs() < 0.01);
    }
    assert!((ansi.size.width - 14.5).abs() < 0.01);
}

#[test]
fn ansi_q_is_left_of_w() {
    let ansi = ansi();
    let q = ansi.cap(KeyCode::Q).unwrap();
    let w = ansi.cap(KeyCode::W).unwrap();
    assert!(q.rect.max_x() <= w.rect.min_x() + 0.001);
    assert_eq!(q.rect.min_y(), w.rect.min_y());
}

#[test]
fn ansi_a_has_character_role() {
    let ansi = ansi();
    assert_eq!(
        ansi.cap(KeyCode::A).map(|c| c.role),
        Some(KeyRole::Character)
    );
    assert_eq!(
        ansi.cap(KeyCode::SPACE).map(|c| c.role),
        Some(KeyRole::Space)
    );
}

#[test]
fn iso_has_section_key_top_left() {
    let s = iso().cap(KeyCode::ISO_SECTION).unwrap();
    assert_eq!(s.rect.min_x(), 0.0);
    assert!((s.rect.min_y() - KeyboardGeometry::ROW_ORIGIN).abs() < 0.001);
}

#[test]
fn iso_grave_sits_between_left_shift_and_z() {
    let iso = iso();
    let shift = iso.cap(KeyCode::LEFT_SHIFT).unwrap();
    let grave = iso.cap(KeyCode::GRAVE).unwrap();
    let z = iso.cap(KeyCode::Z).unwrap();
    assert!(shift.rect.max_x() <= grave.rect.min_x() + 0.001);
    assert!(grave.rect.max_x() <= z.rect.min_x() + 0.001);
    assert_eq!(grave.rect.min_y(), z.rect.min_y());
}

#[test]
fn iso_return_spans_two_rows() {
    let ret = iso().cap(KeyCode::RETURN).unwrap();
    assert!((ret.rect.height() - 2.0 * KeyboardGeometry::ROW_PITCH).abs() < 0.01);
}

#[test]
fn jis_has_yen_and_kana() {
    let jis = jis();
    assert!(jis.cap(KeyCode::JIS_YEN).is_some());
    assert!(jis.cap(KeyCode::JIS_KANA).is_some());
    assert!(jis.cap(KeyCode::JIS_EISU).is_some());
    assert!(jis.cap(KeyCode::JIS_UNDERSCORE).is_some());
}

#[test]
fn escape_and_f_keys_map_to_strip() {
    let ansi = ansi();
    let esc = ansi.strip_target(KeyCode::ESCAPE).unwrap();
    let f5 = ansi.strip_target(KeyCode::F5).unwrap();
    let f12 = ansi.strip_target(KeyCode::F12).unwrap();
    assert!(ansi.strip_rect.contains(Point::new(f5.mid_x(), f5.mid_y())));
    assert!(esc.mid_x() < f5.mid_x() && f5.mid_x() < f12.mid_x());
    assert!(ansi.strip_target(KeyCode::A).is_none());
}

#[test]
fn unknown_key_code_returns_nil() {
    let ansi = ansi();
    assert!(ansi.cap(KeyCode(0x47)).is_none()); // keypad clear
    assert!(ansi.strip_target(KeyCode(0x47)).is_none());
}

#[test]
fn modifiers_have_sides() {
    let ansi = ansi();
    assert_eq!(
        ansi.cap(KeyCode::LEFT_SHIFT).map(|c| c.role),
        Some(KeyRole::Modifier(ModifierKind::Shift, Side::Left))
    );
    assert_eq!(
        ansi.cap(KeyCode::RIGHT_COMMAND).map(|c| c.role),
        Some(KeyRole::Modifier(ModifierKind::Command, Side::Right))
    );
    assert_eq!(
        ansi.cap(KeyCode::OPTION).map(|c| c.role),
        Some(KeyRole::Modifier(ModifierKind::Option, Side::Left))
    );
}

#[test]
fn aliases_resolve_to_canonical_caps() {
    // forward delete -> delete, keypad 5 -> 5, right control -> control (MacBooks have no right control)
    let ansi = ansi();
    assert_eq!(
        ansi.cap(KeyCode::FORWARD_DELETE).map(|c| c.code),
        Some(KeyCode::DELETE)
    );
    assert_eq!(
        ansi.cap(KeyCode::KEYPAD5).map(|c| c.code),
        Some(KeyCode::FIVE)
    );
    assert_eq!(
        ansi.cap(KeyCode::RIGHT_CONTROL).map(|c| c.code),
        Some(KeyCode::CONTROL)
    );
    assert_eq!(
        ansi.cap(KeyCode(0x45)).map(|c| c.code),
        Some(KeyCode::EQUAL)
    ); // keypad +
    assert_eq!(
        ansi.cap(KeyCode(0x4B)).map(|c| c.code),
        Some(KeyCode::SLASH)
    ); // keypad /
}

#[test]
fn every_cap_code_is_unique_and_lookup_round_trips() {
    for layout in [ansi(), iso(), jis()] {
        let codes: Vec<KeyCode> = layout.keys.iter().map(|k| k.code).collect();
        let unique: HashSet<KeyCode> = codes.iter().copied().collect();
        assert_eq!(unique.len(), codes.len());
        for key in &layout.keys {
            assert_eq!(layout.cap(key.code), Some(*key));
        }
    }
}
