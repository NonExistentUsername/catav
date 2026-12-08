use catav_core::geom::{Rect, Size, Vector};
use catav_core::placement::{CornerAnchor, FullScreen, Placement, ScreenCorner};
use std::collections::BTreeMap;

fn visible() -> Rect {
    Rect::new(0.0, 80.0, 1512.0, 870.0) // above a Dock
}

fn size() -> Size {
    Size::new(180.0, 155.0)
}

fn frames(pairs: &[(u32, Rect)]) -> BTreeMap<u32, Rect> {
    pairs.iter().copied().collect()
}

#[test]
fn anchor_round_trip() {
    let fs = [
        Rect::new(30.0, 100.0, 180.0, 155.0),
        Rect::new(1300.0, 110.0, 180.0, 155.0),
        Rect::new(40.0, 760.0, 180.0, 155.0),
        Rect::new(1290.0, 740.0, 180.0, 155.0),
    ];
    let corners = [
        ScreenCorner::BottomLeft,
        ScreenCorner::BottomRight,
        ScreenCorner::TopLeft,
        ScreenCorner::TopRight,
    ];
    for (f, c) in fs.iter().zip(corners) {
        let a = Placement::anchor(f, &visible(), 1);
        assert_eq!(a.corner, c);
        let back = Placement::frame(&a, f.size, &frames(&[(1, visible())]), 1);
        assert!(
            (back.min_x() - f.min_x()).abs() < 0.001 && (back.min_y() - f.min_y()).abs() < 0.001
        );
    }
}

#[test]
fn restores_onto_main_when_display_missing() {
    let a = CornerAnchor {
        display_id: 99,
        corner: ScreenCorner::BottomRight,
        offset: Vector::new(16.0, 16.0),
    };
    let f = Placement::frame(&a, size(), &frames(&[(1, visible())]), 1);
    assert!(visible().contains_rect(&f));
    assert!((f.max_x() - (visible().max_x() - 16.0)).abs() < 0.001);
}

#[test]
fn clamps_when_visible_frame_shrinks() {
    let a = CornerAnchor {
        display_id: 1,
        corner: ScreenCorner::BottomLeft,
        offset: Vector::new(1400.0, 900.0),
    };
    let small = Rect::new(0.0, 0.0, 1024.0, 700.0);
    let f = Placement::frame(&a, size(), &frames(&[(1, small)]), 1);
    assert!(small.contains_rect(&f));
}

#[test]
fn clamp_moves_rect_inside() {
    let r = Placement::clamp(&Rect::new(-50.0, 2000.0, 100.0, 100.0), &visible());
    assert!(visible().contains_rect(&r));
}

#[test]
fn default_is_bottom_right_above_dock() {
    let f = Placement::default_frame(size(), &visible());
    assert!((f.max_x() - (visible().max_x() - 16.0)).abs() < 0.001);
    assert!((f.min_y() - (visible().min_y() + 16.0)).abs() < 0.001);
}

#[test]
fn full_screen_detects_exact_match() {
    let screen = Rect::new(0.0, 0.0, 1512.0, 982.0);
    assert!(FullScreen::is_full_screen(
        &[Rect::new(0.0, 0.0, 1512.0, 982.0)],
        &screen
    ));
}

#[test]
fn full_screen_ignores_smaller_window() {
    let screen = Rect::new(0.0, 0.0, 1512.0, 982.0);
    assert!(!FullScreen::is_full_screen(
        &[Rect::new(0.0, 25.0, 1512.0, 957.0)],
        &screen
    ));
    assert!(!FullScreen::is_full_screen(&[], &screen));
}

#[test]
fn target_frame_falls_back_to_default_and_lowest_display() {
    let two = frames(&[(7, visible()), (3, Rect::new(2000.0, 0.0, 1000.0, 800.0))]);
    // No anchor, main missing: the lowest display id stands in as main.
    let f = Placement::target_frame(None, size(), &two, Some(99), None).unwrap();
    assert_eq!(
        f,
        Placement::default_frame(size(), &Rect::new(2000.0, 0.0, 1000.0, 800.0))
    );
    // Preferred display wins when present.
    let f = Placement::target_frame(None, size(), &two, Some(3), Some(7)).unwrap();
    assert_eq!(f, Placement::default_frame(size(), &visible()));
    assert!(Placement::target_frame(None, size(), &BTreeMap::new(), None, None).is_none());
}

#[test]
fn json_matches_the_saved_format() {
    // The saved format: a vector is [dx, dy]; displayID keeps its capitalisation; enum is its name.
    let a = CornerAnchor {
        display_id: 2,
        corner: ScreenCorner::TopLeft,
        offset: Vector::new(16.0, 24.5),
    };
    let v: serde_json::Value = serde_json::to_value(a).unwrap();
    assert_eq!(
        v,
        serde_json::json!({"displayID": 2, "corner": "topLeft", "offset": [16.0, 24.5]})
    );
    let back: CornerAnchor = serde_json::from_value(v).unwrap();
    assert_eq!(back, a);
}
