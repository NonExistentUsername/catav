//! Where the cat lives (`Placement/Placement.swift`, `Placement/FullScreen.swift`).

use crate::geom::{Point, Rect, Size, Vector};
use crate::math::{max, min};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScreenCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// CoreGraphics' `Codable` encodes a `CGVector` as the array `[dx, dy]`.
mod vector_array {
    use crate::geom::Vector;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &Vector, s: S) -> Result<S::Ok, S::Error> {
        [v.dx, v.dy].serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vector, D::Error> {
        let [dx, dy] = <[f64; 2]>::deserialize(d)?;
        Ok(Vector { dx, dy })
    }
}

/// Where the cat lives, stored relative to the nearest corner of a display's visible frame
/// (y up) so it survives resolution, Dock and display changes.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct CornerAnchor {
    #[serde(rename = "displayID")]
    pub display_id: u32,
    pub corner: ScreenCorner,
    /// Inward distance from the corner to the window's matching corner.
    #[serde(with = "vector_array")]
    pub offset: Vector,
}

pub struct Placement;

impl Placement {
    pub const MARGIN: f64 = 16.0;

    pub fn anchor(frame: &Rect, visible: &Rect, display_id: u32) -> CornerAnchor {
        let left = frame.mid_x() < visible.mid_x();
        let bottom = frame.mid_y() < visible.mid_y();
        let corner = if bottom {
            if left {
                ScreenCorner::BottomLeft
            } else {
                ScreenCorner::BottomRight
            }
        } else if left {
            ScreenCorner::TopLeft
        } else {
            ScreenCorner::TopRight
        };
        let dx = if left {
            frame.min_x() - visible.min_x()
        } else {
            visible.max_x() - frame.max_x()
        };
        let dy = if bottom {
            frame.min_y() - visible.min_y()
        } else {
            visible.max_y() - frame.max_y()
        };
        CornerAnchor {
            display_id,
            corner,
            offset: Vector::new(dx, dy),
        }
    }

    /// Falls back to the main display, then to the lowest display id (Swift took an arbitrary one).
    pub fn frame(
        anchor: &CornerAnchor,
        size: Size,
        visible_frames: &BTreeMap<u32, Rect>,
        main_id: u32,
    ) -> Rect {
        let Some(visible) = visible_frames
            .get(&anchor.display_id)
            .or_else(|| visible_frames.get(&main_id))
            .or_else(|| visible_frames.values().next())
        else {
            return Rect::from_origin_size(Point::ZERO, size);
        };
        let (x, y) = match anchor.corner {
            ScreenCorner::BottomLeft => (
                visible.min_x() + anchor.offset.dx,
                visible.min_y() + anchor.offset.dy,
            ),
            ScreenCorner::BottomRight => (
                visible.max_x() - anchor.offset.dx - size.width,
                visible.min_y() + anchor.offset.dy,
            ),
            ScreenCorner::TopLeft => (
                visible.min_x() + anchor.offset.dx,
                visible.max_y() - anchor.offset.dy - size.height,
            ),
            ScreenCorner::TopRight => (
                visible.max_x() - anchor.offset.dx - size.width,
                visible.max_y() - anchor.offset.dy - size.height,
            ),
        };
        Placement::clamp(&Rect::from_origin_size(Point::new(x, y), size), visible)
    }

    /// Moves `rect` the least amount needed to sit fully inside `bounds`.
    pub fn clamp(rect: &Rect, bounds: &Rect) -> Rect {
        let mut r = *rect;
        if r.width() > bounds.width() {
            r.origin.x = bounds.min_x();
        } else {
            r.origin.x = min(max(r.min_x(), bounds.min_x()), bounds.max_x() - r.width());
        }
        if r.height() > bounds.height() {
            r.origin.y = bounds.min_y();
        } else {
            r.origin.y = min(max(r.min_y(), bounds.min_y()), bounds.max_y() - r.height());
        }
        r
    }

    /// Where the cat should be: its saved anchor, else the default corner of the preferred display
    /// (falling back to the main one). `None` when no displays are attached.
    pub fn target_frame(
        anchor: Option<&CornerAnchor>,
        size: Size,
        visible_frames: &BTreeMap<u32, Rect>,
        main_id: Option<u32>,
        preferred_id: Option<u32>,
    ) -> Option<Rect> {
        let lowest = *visible_frames.keys().next()?;
        let main = main_id
            .filter(|id| visible_frames.contains_key(id))
            .unwrap_or(lowest);
        if let Some(anchor) = anchor {
            return Some(Placement::frame(anchor, size, visible_frames, main));
        }
        let visible = preferred_id
            .and_then(|id| visible_frames.get(&id))
            .unwrap_or(&visible_frames[&main]);
        Some(Placement::default_frame(size, visible))
    }

    /// Bottom-right of the main display's visible frame (above the Dock), with a 16 pt margin.
    pub fn default_frame(size: Size, main_visible: &Rect) -> Rect {
        Rect::new(
            main_visible.max_x() - Placement::MARGIN - size.width,
            main_visible.min_y() + Placement::MARGIN,
            size.width,
            size.height,
        )
    }
}

pub struct FullScreen;

impl FullScreen {
    /// True when one of the app's windows covers the whole screen (within 1 pt).
    /// Both rectangles must be in the same coordinate space.
    pub fn is_full_screen(app_window_bounds: &[Rect], screen_frame: &Rect) -> bool {
        app_window_bounds.iter().any(|w| {
            (w.width() - screen_frame.width()).abs() <= 1.0
                && (w.height() - screen_frame.height()).abs() <= 1.0
                && (w.min_x() - screen_frame.min_x()).abs() <= 1.0
                && (w.min_y() - screen_frame.min_y()).abs() <= 1.0
        })
    }
}
