//! Plain geometry (CoreGraphics' CGPoint/CGVector/CGSize/CGRect) and `Rig/Geometry.swift`'s helpers.

use crate::math::{max, min};
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Vector {
    pub dx: f64,
    pub dy: f64,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Point {
    pub const ZERO: Point = Point { x: 0.0, y: 0.0 };

    pub fn new(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    pub fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    /// Unit vector in the same direction; `ZERO` stays `ZERO`.
    pub fn normalized(self) -> Point {
        let l = self.length();
        if l > 1e-12 {
            Point::new(self.x / l, self.y / l)
        } else {
            Point::ZERO
        }
    }

    pub fn distance(self, p: Point) -> f64 {
        (self - p).length()
    }

    pub fn lerp(a: Point, b: Point, t: f64) -> Point {
        Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
    }
}

impl Add for Point {
    type Output = Point;
    fn add(self, b: Point) -> Point {
        Point::new(self.x + b.x, self.y + b.y)
    }
}

impl Sub for Point {
    type Output = Point;
    fn sub(self, b: Point) -> Point {
        Point::new(self.x - b.x, self.y - b.y)
    }
}

impl Mul<f64> for Point {
    type Output = Point;
    fn mul(self, k: f64) -> Point {
        Point::new(self.x * k, self.y * k)
    }
}

impl Add<Vector> for Point {
    type Output = Point;
    fn add(self, v: Vector) -> Point {
        Point::new(self.x + v.dx, self.y + v.dy)
    }
}

impl Vector {
    pub const ZERO: Vector = Vector { dx: 0.0, dy: 0.0 };

    pub fn new(dx: f64, dy: f64) -> Vector {
        Vector { dx, dy }
    }

    pub fn lerp(a: Vector, b: Vector, t: f64) -> Vector {
        Vector::new(a.dx + (b.dx - a.dx) * t, a.dy + (b.dy - a.dy) * t)
    }
}

impl Add for Vector {
    type Output = Vector;
    fn add(self, b: Vector) -> Vector {
        Vector::new(self.dx + b.dx, self.dy + b.dy)
    }
}

impl Mul<f64> for Vector {
    type Output = Vector;
    fn mul(self, k: f64) -> Vector {
        Vector::new(self.dx * k, self.dy * k)
    }
}

impl Size {
    pub const ZERO: Size = Size {
        width: 0.0,
        height: 0.0,
    };

    pub fn new(width: f64, height: f64) -> Size {
        Size { width, height }
    }
}

impl Rect {
    pub const ZERO: Rect = Rect {
        origin: Point::ZERO,
        size: Size::ZERO,
    };

    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    pub fn from_origin_size(origin: Point, size: Size) -> Rect {
        Rect { origin, size }
    }

    pub fn width(&self) -> f64 {
        self.size.width.abs()
    }

    pub fn height(&self) -> f64 {
        self.size.height.abs()
    }

    pub fn min_x(&self) -> f64 {
        min(self.origin.x, self.origin.x + self.size.width)
    }

    pub fn max_x(&self) -> f64 {
        max(self.origin.x, self.origin.x + self.size.width)
    }

    pub fn min_y(&self) -> f64 {
        min(self.origin.y, self.origin.y + self.size.height)
    }

    pub fn max_y(&self) -> f64 {
        max(self.origin.y, self.origin.y + self.size.height)
    }

    pub fn mid_x(&self) -> f64 {
        self.min_x() + self.width() / 2.0
    }

    pub fn mid_y(&self) -> f64 {
        self.min_y() + self.height() / 2.0
    }

    /// Same rect with non-negative width and height.
    pub fn standardized(&self) -> Rect {
        Rect::new(self.min_x(), self.min_y(), self.width(), self.height())
    }

    pub fn is_empty(&self) -> bool {
        self.width() == 0.0 || self.height() == 0.0
    }

    /// CGRect.insetBy: shrinks each side by `dx`/`dy` (grows when negative).
    pub fn inset_by(&self, dx: f64, dy: f64) -> Rect {
        let r = self.standardized();
        let out = Rect::new(
            r.origin.x + dx,
            r.origin.y + dy,
            r.size.width - 2.0 * dx,
            r.size.height - 2.0 * dy,
        );
        if out.size.width < 0.0 || out.size.height < 0.0 {
            Rect::ZERO
        } else {
            out
        }
    }

    pub fn offset_by(&self, dx: f64, dy: f64) -> Rect {
        Rect::new(
            self.origin.x + dx,
            self.origin.y + dy,
            self.size.width,
            self.size.height,
        )
    }

    /// CGRect.contains(CGPoint): half-open, so the max edges are outside.
    pub fn contains(&self, p: Point) -> bool {
        !self.is_empty()
            && p.x >= self.min_x()
            && p.x < self.max_x()
            && p.y >= self.min_y()
            && p.y < self.max_y()
    }

    /// CGRect.contains(CGRect).
    pub fn contains_rect(&self, other: &Rect) -> bool {
        self.union(other) == *self
    }

    /// CGRect.union: the smallest standardized rect holding both.
    pub fn union(&self, other: &Rect) -> Rect {
        let x0 = min(self.min_x(), other.min_x());
        let y0 = min(self.min_y(), other.min_y());
        let x1 = max(self.max_x(), other.max_x());
        let y1 = max(self.max_y(), other.max_y());
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        !self.is_empty()
            && !other.is_empty()
            && self.min_x() < other.max_x()
            && other.min_x() < self.max_x()
            && self.min_y() < other.max_y()
            && other.min_y() < self.max_y()
    }
}

pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Swift's generic `clamp`, `min(max(v, lo), hi)`, for `f64`.
pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    min(max(v, lo), hi)
}

/// 0…1 → 0…1 with gentle ease in and out.
pub fn smoothstep(t: f64) -> f64 {
    let x = clamp(t, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
