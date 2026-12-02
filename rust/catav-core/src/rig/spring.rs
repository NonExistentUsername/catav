//! `Rig/Spring.swift`.

use crate::geom::Point;
use crate::math::max;
use std::f64::consts::LN_2;

/// Critically damped spring with an exact (frame-rate independent) update.
/// `half_life` is the time for the remaining distance to the target to halve.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spring {
    pub value: f64,
    pub velocity: f64,
    pub target: f64,
    pub half_life: f64,
}

impl Spring {
    /// `target` defaults to `value` when `None`.
    pub fn new(value: f64, target: Option<f64>, half_life: f64) -> Spring {
        Spring {
            value,
            velocity: 0.0,
            target: target.unwrap_or(value),
            half_life,
        }
    }

    pub fn step(&mut self, dt: f64) {
        if dt <= 0.0 {
            return;
        }
        let y = (4.0 * LN_2) / (max(self.half_life, 1e-5)) / 2.0;
        let j0 = self.value - self.target;
        let j1 = self.velocity + j0 * y;
        let eydt = (-y * dt).exp();
        self.value = eydt * (j0 + j1 * dt) + self.target;
        self.velocity = eydt * (self.velocity - j1 * y * dt);
    }

    /// Adds an instantaneous push (used for the tail flick on each keystroke).
    pub fn kick(&mut self, impulse: f64) {
        self.velocity += impulse;
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SpringPoint {
    xs: Spring,
    ys: Spring,
}

impl SpringPoint {
    pub fn new(value: Point, target: Option<Point>, half_life: f64) -> SpringPoint {
        SpringPoint {
            xs: Spring::new(value.x, target.map(|t| t.x), half_life),
            ys: Spring::new(value.y, target.map(|t| t.y), half_life),
        }
    }

    pub fn value(&self) -> Point {
        Point::new(self.xs.value, self.ys.value)
    }

    pub fn set_value(&mut self, v: Point) {
        self.xs.value = v.x;
        self.ys.value = v.y;
    }

    pub fn target(&self) -> Point {
        Point::new(self.xs.target, self.ys.target)
    }

    pub fn set_target(&mut self, t: Point) {
        self.xs.target = t.x;
        self.ys.target = t.y;
    }

    pub fn half_life(&self) -> f64 {
        self.xs.half_life
    }

    pub fn set_half_life(&mut self, h: f64) {
        self.xs.half_life = h;
        self.ys.half_life = h;
    }

    pub fn step(&mut self, dt: f64) {
        self.xs.step(dt);
        self.ys.step(dt);
    }
}

/// A tail made of segments, each following its target angle with more lag toward the tip,
/// which gives the whip-like follow-through of a real tail.
#[derive(Clone, PartialEq, Debug)]
pub struct TailChain {
    pub length: f64,
    springs: Vec<Spring>,
}

impl TailChain {
    pub fn new(segments: i64, length: f64) -> TailChain {
        let count = std::cmp::max(segments, 2);
        let springs = (0..count)
            .map(|i| Spring::new(0.0, None, 0.07 + 0.045 * (i as f64)))
            .collect();
        TailChain { length, springs }
    }

    /// World angles (radians, 0 = +x, y down) of each segment.
    pub fn angles(&self) -> Vec<f64> {
        self.springs.iter().map(|s| s.value).collect()
    }

    pub fn step(&mut self, base_angle: f64, curl: f64, dt: f64) {
        let n = (self.springs.len() - 1) as f64;
        for i in 0..self.springs.len() {
            self.springs[i].target = base_angle + curl * (i as f64) / n;
            self.springs[i].step(dt);
        }
    }

    /// Joint positions starting at `base` (segments + 1 points).
    pub fn points(&self, base: Point) -> Vec<Point> {
        let mut p = base;
        let mut out = vec![p];
        for a in self.angles() {
            p = p + Point::new(a.cos(), a.sin()) * self.length;
            out.push(p);
        }
        out
    }
}
