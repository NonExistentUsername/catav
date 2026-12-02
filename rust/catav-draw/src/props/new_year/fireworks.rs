//! `CatKit/Modules/NewYear/Fireworks.swift`'s `FireworksDrawing` (the prop is
//! `catav_core::modules::new_year::fireworks`, its schedule `fireworks_schedule`).

use crate::color::RGBA;
use crate::display_list::{Node, NodeId, Shadow};
use crate::path::{Affine, MutablePath};
use crate::props::{dashed, line, presence, shape, solid};
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::geom::{Point, Rect, Vector};
use catav_core::layout::CatLayout;
use catav_core::math::{max, min};
use catav_core::modules::new_year::fireworks_schedule::{Burst, FireworksSchedule};
use catav_core::modules::new_year::new_year_clock::NewYearClock;
use catav_core::random::Random;
use std::f64::consts::PI;

const ID: fn(&'static str) -> NodeId = NodeId::new;

/// A trail segment along each spark: from, to (fractions of its reach), alpha, width.
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub from: f64,
    pub to: f64,
    pub alpha: f64,
    pub width: f64,
}

/// A slot's colors, from its burst's palette (`assign`).
#[derive(Clone, Copy, Debug)]
struct SlotLook {
    trails: [RGBA; 3],
    head_fill: RGBA,
    head_stroke: RGBA,
    tip: RGBA,
}

/// One burst's layers, reused from burst to burst.
#[derive(Clone, Debug, Default)]
struct Slot {
    burst: Option<Burst>,
    angles: Vec<f64>,
    reach: Vec<f64>,
    /// Its layers' colors: none until a burst is first assigned to it.
    look: Option<SlotLook>,
}

/// A piece of confetti, or a streamer.
#[derive(Clone, Copy, Debug)]
struct Piece {
    x: f64,
    y: f64,
    speed: f64,
    sway: f64,
    sway_rate: f64,
    phase: f64,
    rotation: f64,
    spin: f64,
    tumble: f64,
    color: usize,
    streamer: bool,
}

/// The approved bursts (sparks flying out with tapering trails, drooping and fading), a rocket
/// streak rising before each, and confetti over everything for the first 15 s of the year.
///
/// Up to six bursts show at once, each in a slot: a new burst takes the first free one (bursts
/// beyond six aren't drawn), and later slots draw over earlier ones. Slots are given out as
/// frames are drawn, so the picture depends on the frames drawn before.
pub struct FireworksDrawing {
    slots: Vec<Slot>,
    pieces: Vec<Piece>,
    /// The evening's seed (−1 before the first draw) and its bursts.
    seed: i64,
    night: Vec<Burst>,
}

impl FireworksDrawing {
    pub const SEGMENTS: [Segment; 3] = [
        Segment {
            from: 0.35,
            to: 0.6,
            alpha: 0.14,
            width: 0.35,
        },
        Segment {
            from: 0.6,
            to: 0.82,
            alpha: 0.32,
            width: 0.55,
        },
        Segment {
            from: 0.82,
            to: 1.0,
            alpha: 0.7,
            width: 0.75,
        },
    ];
    pub const ROCKET_TIME: f64 = 0.7;
    pub const CONFETTI_TIME: f64 = 15.0;
    pub const CONFETTI_COLORS: [u32; 6] =
        [0xF4C02F, 0xE8459A, 0x2DC2B3, 0xFFFFFF, 0xE53B4A, 0x4C6CF2];

    pub fn new(_layout: &CatLayout) -> FireworksDrawing {
        let mut rng = Random::new(2031);
        let pieces = (0..46)
            .map(|i| {
                let mut r = |lo: f64, hi: f64| rng.in_closed(lo..=hi);
                // In argument order, as Swift evaluates them.
                let x = r(4.0, 196.0);
                let y = r(-70.0, -4.0);
                let speed = r(10.0, 16.0);
                let sway = r(2.0, 4.0);
                let sway_rate = r(1.0, 2.0);
                let phase = r(0.0, 2.0 * PI);
                let rotation = r(0.0, 2.0 * PI);
                let spin = r(-3.0, 3.0);
                let tumble = r(0.0, 2.0 * PI);
                let color = r(0.0, 5.999) as usize;
                Piece {
                    x,
                    y,
                    speed,
                    sway,
                    sway_rate,
                    phase,
                    rotation,
                    spin,
                    tumble,
                    color,
                    streamer: i % 7 == 0,
                }
            })
            .collect();
        FireworksDrawing {
            slots: vec![Slot::default(); 6],
            pieces,
            seed: -1,
            night: vec![],
        }
    }

    fn assign(slot: &mut Slot, b: &Burst) {
        slot.burst = Some(*b);
        let mut rng = Random::new(b.seed);
        slot.angles = (0..b.sparks)
            .map(|i| i as f64 / b.sparks as f64 * 2.0 * PI + rng.in_closed(-0.08..=0.08))
            .collect();
        slot.reach = (0..b.sparks).map(|_| rng.in_closed(0.86..=1.0)).collect();
        let palettes = &FireworksSchedule::PALETTES;
        let (trail, head, tip) = palettes[b.palette.rem_euclid(palettes.len() as i64) as usize];
        slot.look = Some(SlotLook {
            trails: Self::SEGMENTS.map(|seg| RGBA::hex(trail, seg.alpha)),
            head_fill: RGBA::hex(head, 1.0),
            head_stroke: RGBA::hex(trail, 0.6),
            tip: RGBA::hex(tip, 0.9),
        });
    }

    /// The approved burst at `age` seconds: sparks fly out fast, droop, and fade from 55 % of its
    /// life.
    fn update(index: u32, slot: &Slot, b: &Burst, age: f64) -> Node {
        let u = min(max(age / FireworksSchedule::LIFE, 0.0), 1.0);
        let (big_r, o) = (b.radius, b.center);
        let reach = big_r * (1.0 - (1.0 - min(u * 1.6, 1.0)).powf(3.0));
        let droop = 5.0 * u * u;
        let point = |a: f64, r: f64| {
            Point::new(
                o.x + a.cos() * r,
                o.y + a.sin() * r + droop * (r / big_r) * (r / big_r),
            )
        };
        let mut trails = Self::SEGMENTS.map(|_| MutablePath::new());
        let (mut heads, mut tips) = (MutablePath::new(), MutablePath::new());
        for (i, &a) in slot.angles.iter().enumerate() {
            let r = reach * slot.reach[i];
            for (k, seg) in Self::SEGMENTS.iter().enumerate() {
                trails[k].move_to(point(a, r * seg.from));
                trails[k].add_quad_curve(
                    point(a, r * seg.to),
                    point(a, r * (seg.from + seg.to) / 2.0),
                );
            }
            let h = point(a, r);
            heads.add_ellipse(Rect::new(h.x - 0.75, h.y - 0.75, 1.5, 1.5));
            if i % 2 == 0 {
                let tp = point(a + 0.06, r * 1.1);
                tips.add_ellipse(Rect::new(tp.x - 0.42, tp.y - 0.42, 0.84, 0.84));
            }
        }
        let look = slot.look;
        let mut layers = vec![];
        for (k, seg) in Self::SEGMENTS.iter().enumerate() {
            layers.extend(shape(
                NodeId::indexed("burstTrail", k as u32),
                &trails[k],
                None,
                look.and_then(|l| line(l.trails[k], seg.width)),
            ));
        }
        layers.extend(shape(
            ID("burstHeads"),
            &heads,
            look.and_then(|l| solid(l.head_fill)),
            look.and_then(|l| line(l.head_stroke, 0.25)),
        ));
        layers.extend(shape(
            ID("burstTips"),
            &tips,
            look.and_then(|l| solid(l.tip)),
            None,
        ));
        let opacity = (1.0 - max(0.0, u - 0.55) / 0.45) as f32;
        Node::group(NodeId::indexed("burst", index), layers).with_opacity(opacity)
    }

    /// A streak rising for the last 0.7 s before each burst, from below the cat's shoulders.
    fn rockets(&self, s: f64) -> Vec<Node> {
        let first = FireworksSchedule::first_after(s, &self.night);
        let rising = self.night[first..]
            .iter()
            .take_while(|b| b.time <= s + Self::ROCKET_TIME);
        let (mut path, mut heads) = (MutablePath::new(), MutablePath::new());
        for b in rising {
            let p = 1.0 - (b.time - s) / Self::ROCKET_TIME;
            let e = 1.0 - (1.0 - p) * (1.0 - p);
            let start = Point::new(b.center.x + if b.right { 5.0 } else { -5.0 }, 104.0);
            let head = Point::new(
                start.x + (b.center.x - start.x) * e,
                start.y + (b.center.y - start.y) * e,
            );
            let tail = Point::new(
                head.x + (start.x - head.x) * 0.35,
                head.y + (start.y - head.y) * 0.35,
            );
            path.move_to(tail);
            path.add_line(head);
            heads.add_ellipse(Rect::new(head.x - 0.8, head.y - 0.8, 1.6, 1.6));
        }
        let mut out = vec![];
        out.extend(shape(
            ID("rockets"),
            &path,
            None,
            dashed(RGBA::hex(0xFFD27A, 0.55), 0.5, &[0.6, 0.9]),
        ));
        // The heads glow: a shadow cast from what they draw, on screen and in `render(in:)`
        // alike (the layer has no shadow path).
        out.extend(
            shape(
                ID("rocketHeads"),
                &heads,
                solid(RGBA::hex(0xFFF6DA, 1.0)),
                None,
            )
            .map(|n| {
                n.with_shadow(Shadow {
                    color: RGBA::hex(0xFFC85A, 1.0),
                    opacity: 0.9,
                    radius: 1.6,
                    offset: Vector::ZERO,
                    path: None,
                })
            }),
        );
        out
    }

    /// Confetti for the first 15 s of the year, tumbling down over everything, fading out at
    /// the end: its layers and its opacity, `None` while it is hidden.
    fn confetti(&self, s: f64) -> Option<(Vec<Node>, f32)> {
        let showing = (0.0..Self::CONFETTI_TIME).contains(&s);
        if !showing {
            return None;
        }
        let t = s;
        let mut piece_paths = Self::CONFETTI_COLORS.map(|_| MutablePath::new());
        let mut streamer_paths = Self::CONFETTI_COLORS.map(|_| MutablePath::new());
        for p in &self.pieces {
            let y = p.y + p.speed * t;
            let falling = y > -10.0 && y < 182.0;
            if !falling {
                continue;
            }
            let x = p.x + p.sway * (t * p.sway_rate + p.phase).sin();
            let tr = Affine::translation(x, y).rotated(p.rotation + p.spin * t);
            if p.streamer {
                let mut w = MutablePath::new();
                w.move_to(Point::ZERO);
                w.add_curve(
                    Point::new(0.0, 7.5),
                    Point::new(2.2, 1.8),
                    Point::new(-2.2, 5.4),
                );
                streamer_paths[p.color].add_path(&w, &tr);
            } else {
                let tumble = max(0.25, (p.tumble + 2.4 * t).cos().abs());
                let mut rect = MutablePath::new();
                rect.add_rect(Rect::new(-0.75 * tumble, -1.4, 1.5 * tumble, 2.8));
                piece_paths[p.color].add_path(&rect, &tr);
            }
        }
        let mut layers = vec![];
        for (i, hex) in Self::CONFETTI_COLORS.iter().enumerate() {
            let ix = i as u32;
            layers.extend(shape(
                NodeId::indexed("confettiPieces", ix),
                &piece_paths[i],
                solid(RGBA::hex(*hex, 1.0)),
                line(RGBA::hex(0x1A1420, 0.28), 0.2),
            ));
            layers.extend(shape(
                NodeId::indexed("confettiStreamers", ix),
                &streamer_paths[i],
                None,
                line(RGBA::hex(*hex, 1.0), 0.8),
            ));
        }
        Some((layers, (1.0 - max(0.0, (s - 12.0) / 3.0)) as f32))
    }
}

impl PropArt for FireworksDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        if pose.variant != self.seed {
            self.seed = pose.variant;
            self.night = FireworksSchedule::night(std::cmp::max(pose.variant, 0) as u64);
            for s in &mut self.slots {
                s.burst = None;
            }
        }
        // seconds from midnight
        let s = pose.fill + NewYearClock::EVENING_START;
        let life = FireworksSchedule::LIFE;
        let active = &self.night[FireworksSchedule::first_after(s - life, &self.night)
            ..FireworksSchedule::first_after(s, &self.night)];

        // Keep the slots of bursts still going; give the new ones a free slot.
        for slot in &mut self.slots {
            if let Some(b) = slot.burst
                && !active.iter().any(|a| a.time == b.time)
            {
                slot.burst = None;
            }
        }
        for b in active {
            if self
                .slots
                .iter()
                .any(|sl| sl.burst.is_some_and(|x| x.time == b.time))
            {
                continue;
            }
            let Some(free) = self.slots.iter_mut().find(|sl| sl.burst.is_none()) else {
                break;
            };
            Self::assign(free, b);
        }
        let mut sky = self.rockets(s);
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some(b) = &slot.burst {
                sky.push(Self::update(i as u32, slot, b, s - b.time));
            }
        }
        let o = presence(pose) as f32;
        let front = match self.confetti(s) {
            Some((layers, confetti)) => {
                Node::group(ID("fireworksFront"), layers).with_opacity(o * confetti)
            }
            None => Node::group(ID("fireworksFront"), vec![]),
        };
        PropOutput {
            nodes: vec![
                (
                    PropAnchor::Backdrop,
                    Node::group(ID("fireworksSky"), sky).with_opacity(o),
                ),
                (PropAnchor::Foreground, front),
            ],
            ..PropOutput::default()
        }
    }
}
