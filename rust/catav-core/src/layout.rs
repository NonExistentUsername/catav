//! Where the cat sits in its window, and whether a point is over the cat.

use crate::behavior::paw_planner::Paw;
use crate::geom::{Point, Rect, Size};
use crate::keyboard::keyboard_geometry::KeyboardGeometry;
use crate::math::{max, min};
use crate::rig::foreleg_solver::ForelegRig;

/// Fixed geometry of the cat canvas: 200 x 172 units, origin top-left, y down.
/// Shared by the animator (where paws go) and the renderer (where parts are drawn).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CatLayout {
    pub canvas: Size,

    /// Where the keys live. Height follows the keyboard geometry, foreshortened by `perspective`
    /// so the keyboard reads as lying on the desk in front of the cat.
    pub key_area_origin: Point,
    pub key_area_width: f64,
    pub perspective: f64,
    pub keyboard_padding: f64,

    pub shoulder_l: Point,
    pub shoulder_r: Point,
    /// Paws rest on the keyboard's top bezel ("peeking over the laptop"), keys stay readable.
    pub rest_paw_l: Point,
    pub rest_paw_r: Point,
    /// Bone lengths for the foreleg solver (shoulder, elbow, wrist, paw); its stretch limit caps
    /// how far a paw can reach.
    pub foreleg: ForelegRig,
    /// Forelegs are drawn shoulder to paw, receding into depth.
    pub upper_arm_width: f64,
    pub paw_end_width: f64,

    pub head_pivot: Point,
    pub eye_l: Point,
    pub eye_r: Point,
    pub mouth: Point,
    pub ear_pivot_l: Point,
    pub ear_pivot_r: Point,

    pub body_base: Point,
    pub tail_base: Point,
    pub tail_segments: i64,
    pub tail_segment_length: f64,

    pub head_hit_rect: Rect,
    pub back_hit_rect: Rect,
}

impl Default for CatLayout {
    fn default() -> CatLayout {
        CatLayout::standard()
    }
}

impl CatLayout {
    pub fn standard() -> CatLayout {
        CatLayout {
            canvas: Size::new(200.0, 172.0),
            key_area_origin: Point::new(22.0, 113.0),
            key_area_width: 156.0,
            perspective: 0.62,
            keyboard_padding: 5.0,
            shoulder_l: Point::new(84.0, 102.0),
            shoulder_r: Point::new(116.0, 102.0),
            rest_paw_l: Point::new(89.0, 110.5),
            rest_paw_r: Point::new(111.0, 110.5),
            foreleg: ForelegRig::STANDARD,
            upper_arm_width: 13.0,
            paw_end_width: 10.0,
            head_pivot: Point::new(100.0, 86.0),
            eye_l: Point::new(87.0, 63.0),
            eye_r: Point::new(113.0, 63.0),
            mouth: Point::new(100.0, 73.0),
            ear_pivot_l: Point::new(83.0, 47.0),
            ear_pivot_r: Point::new(117.0, 47.0),
            body_base: Point::new(100.0, 142.0),
            tail_base: Point::new(133.0, 122.0),
            tail_segments: 7,
            tail_segment_length: 6.8,
            head_hit_rect: Rect::new(66.0, 26.0, 68.0, 64.0),
            back_hit_rect: Rect::new(62.0, 86.0, 76.0, 28.0),
        }
    }

    pub fn scale(&self, g: &KeyboardGeometry) -> f64 {
        self.key_area_width / g.size.width
    }

    pub fn key_area(&self, g: &KeyboardGeometry) -> Rect {
        Rect::new(
            self.key_area_origin.x,
            self.key_area_origin.y,
            self.key_area_width,
            g.size.height * self.scale(g) * self.perspective,
        )
    }

    pub fn keyboard_base(&self, g: &KeyboardGeometry) -> Rect {
        self.key_area(g)
            .inset_by(-self.keyboard_padding, -self.keyboard_padding)
    }

    pub fn canvas_point(&self, keyboard_point: Point, g: &KeyboardGeometry) -> Point {
        let p = keyboard_point;
        let s = self.scale(g);
        Point::new(
            self.key_area_origin.x + p.x * s,
            self.key_area_origin.y + p.y * s * self.perspective,
        )
    }

    pub fn canvas_rect(&self, key_rect: Rect, g: &KeyboardGeometry) -> Rect {
        let r = key_rect;
        let o = self.canvas_point(r.origin, g);
        let s = self.scale(g);
        Rect::new(o.x, o.y, r.width() * s, r.height() * s * self.perspective)
    }

    pub fn shoulder(&self, paw: Paw) -> Point {
        if paw == Paw::Left {
            self.shoulder_l
        } else {
            self.shoulder_r
        }
    }

    pub fn eye(&self, paw: Paw) -> Point {
        if paw == Paw::Left {
            self.eye_l
        } else {
            self.eye_r
        }
    }

    /// The body leans by rotating about its base (plus a small shift) instead of sliding sideways.
    pub fn lean_angle(&self, lean: f64) -> f64 {
        min(max(lean * 0.0055, -0.12), 0.12)
    }

    /// Where a point attached to the body ends up when the body leans.
    pub fn leaned(&self, p: Point, lean: f64) -> Point {
        let a = self.lean_angle(lean);
        let d = p - self.body_base;
        Point::new(
            self.body_base.x + d.x * a.cos() - d.y * a.sin() + lean * 0.25,
            self.body_base.y + d.x * a.sin() + d.y * a.cos(),
        )
    }

    /// Paws grow slightly as they reach toward the viewer (lower on the keyboard).
    pub fn depth(&self, at_y: f64) -> f64 {
        1.0 + 0.2 * min(max((at_y - 110.0) / 38.0, 0.0), 1.0)
    }

    /// `CatView.isOverCat`: whether a canvas point is on the head or the back.
    pub fn is_over_cat(&self, p: Point) -> bool {
        self.head_hit_rect.contains(p) || self.back_hit_rect.contains(p)
    }
}
