//! `Animation/Layers/PawsLayer.swift`.

use crate::animation::animation_layer::{
    AnimationContext, AnimationFrame, AnimationLayer, PawLanding, PawPair,
};
use crate::animation::pose::PawPose;
use crate::behavior::cat_brain::BrainOutput;
use crate::behavior::key_mirror::PawCommand;
use crate::behavior::modes::mode_tree::ResolvedMode;
use crate::behavior::modes::r#trait::Trait;
use crate::behavior::paw_planner::Paw;
use crate::geom::{Point, clamp, smoothstep};
use crate::keyboard::key_code::KeyCode;
use crate::layout::CatLayout;
use crate::math::max;
use crate::rig::foreleg_solver::ForelegSolver;
use crate::rig::spring::{Spring, SpringPoint};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FreePaws {
    pub half_life: f64,
}

impl FreePaws {
    pub const fn new(half_life: f64) -> FreePaws {
        FreePaws { half_life }
    }
}

impl Trait for FreePaws {
    fn standard() -> FreePaws {
        FreePaws::new(0.1)
    }
}

#[derive(Clone, Copy, Debug)]
struct Arm {
    pos: Point,
    from: Point,
    to: Point,
    t0: f64,
    dur: f64,
    lift: f64,
    moving: bool,
    pending_code: Option<KeyCode>,
    current_code: Option<KeyCode>,
    typing_until: f64,
    holding: Option<KeyCode>,
    free: SpringPoint,
    press: Spring,
    tremble: f64,
    /// Between taps the paw rises off the key, toes curled (0 = down, 1 = hovering).
    hover: Spring,
    landed_at: f64,
}

impl Arm {
    fn new(pos: Point, free: SpringPoint) -> Arm {
        Arm {
            pos,
            from: Point::ZERO,
            to: Point::ZERO,
            t0: 0.0,
            dur: 0.07,
            lift: 0.0,
            moving: false,
            pending_code: None,
            current_code: None,
            typing_until: f64::NEG_INFINITY,
            holding: None,
            free,
            press: Spring::new(0.0, None, 0.05),
            tremble: 0.0,
            hover: Spring::new(0.0, None, 0.06),
            landed_at: f64::NEG_INFINITY,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct KeyVisual {
    down_at: f64,
    release_at: Option<f64>,
    holding: bool,
}

/// The paws: typing moves to keys (each landing goes to `ctx.landings`), or free springs toward
/// `frame.rest_paws` pulled by clips, solved with two-bone IK; and which keys show pressed.
#[derive(Clone, Debug)]
pub struct PawsLayer {
    arms: PawPair<Option<Arm>>,
    keys: BTreeMap<KeyCode, KeyVisual>,
    pending_release: BTreeSet<KeyCode>,
    /// Keys a paw landed on this frame.
    landed_keys: Vec<KeyCode>,
    free_paws: FreePaws,
}

impl PawsLayer {
    pub fn new(layout: &CatLayout) -> PawsLayer {
        PawsLayer {
            arms: PawPair::new(
                Some(Arm::new(
                    layout.rest_paw_l,
                    SpringPoint::new(layout.rest_paw_l, None, 0.1),
                )),
                Some(Arm::new(
                    layout.rest_paw_r,
                    SpringPoint::new(layout.rest_paw_r, None, 0.1),
                )),
            ),
            keys: BTreeMap::new(),
            pending_release: BTreeSet::new(),
            landed_keys: vec![],
            free_paws: FreePaws::standard(),
        }
    }

    fn arm(&self, paw: Paw) -> Arm {
        self.arms[paw].expect("both paws have an arm")
    }

    fn handle(&mut self, c: &PawCommand, ctx: &mut AnimationContext) {
        let now = ctx.now;
        match *c {
            PawCommand::Press {
                paw,
                target,
                hold,
                is_return,
                code,
            } => {
                let goal = ctx.layout.canvas_point(target, &ctx.geometry);
                let mut arm = self.arm(paw);
                if arm.current_code == Some(code)
                    && !arm.moving
                    && let Some(mut kv) = self.keys.get(&code).copied()
                    && (kv.release_at.is_none() || hold)
                {
                    // Key repeat: the paw stays on the key and trembles; the key stays lit.
                    kv.down_at = now;
                    kv.release_at = None;
                    self.keys.insert(code, kv);
                    arm.tremble = 1.0;
                    arm.typing_until = now + 0.35;
                    self.arms[paw] = Some(arm);
                    return;
                }
                if arm.moving
                    && let Some(prev) = arm.pending_code
                {
                    self.land(prev, paw, &mut arm, ctx); // retargeted: still light it
                }
                arm.from = arm.pos;
                arm.to = goal;
                arm.t0 = now;
                let dist = arm.from.distance(goal);
                arm.dur = 0.05 + clamp(dist / 60.0, 0.0, 1.0) * 0.04;
                arm.lift = if is_return {
                    9.0
                } else {
                    clamp(3.5 + dist * 0.06, 3.5, 7.0)
                };
                arm.moving = true;
                arm.pending_code = Some(code);
                arm.current_code = Some(code);
                if hold {
                    arm.holding = Some(code);
                }
                arm.typing_until = now + arm.dur + 0.35;
                self.arms[paw] = Some(arm);
            }
            PawCommand::Release { paw, code } => {
                let mut arm = self.arm(paw);
                if arm.holding == Some(code) {
                    arm.holding = None;
                    arm.typing_until = now + 0.25;
                }
                self.arms[paw] = Some(arm);
                match self.keys.get(&code).copied() {
                    Some(mut kv) if kv.release_at.is_none() => {
                        kv.release_at = Some(max(now, kv.down_at + 0.05));
                        kv.holding = false;
                        self.keys.insert(code, kv);
                    }
                    Some(_) => {}
                    None => {
                        self.pending_release.insert(code);
                    }
                }
            }
        }
    }

    fn land(&mut self, code: KeyCode, paw: Paw, arm: &mut Arm, ctx: &mut AnimationContext) {
        let now = ctx.now;
        let released = self.pending_release.remove(&code);
        self.keys.insert(
            code,
            KeyVisual {
                down_at: now,
                release_at: if released { Some(now + 0.05) } else { None },
                holding: arm.holding == Some(code) && !released,
            },
        );
        self.landed_keys.push(code);
        arm.press.value = 1.0;
        arm.landed_at = now;
        ctx.landings.push(PawLanding::new(paw, code));
    }
}

impl AnimationLayer for PawsLayer {
    fn enter(
        &mut self,
        mode: &ResolvedMode,
        _previous: &ResolvedMode,
        _ctx: &mut AnimationContext,
    ) {
        self.free_paws = mode.get::<FreePaws>();
    }

    fn receive(&mut self, output: &BrainOutput, ctx: &mut AnimationContext) {
        self.landed_keys = vec![];
        for c in &output.paw_commands {
            self.handle(c, ctx);
        }
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        let t = ctx.now;
        let dtf = ctx.dt;
        let motion = ctx.motion();
        let mut p = frame.pose.clone();
        for paw in Paw::ALL {
            let shoulder = ctx.layout.leaned(ctx.layout.shoulder(paw), p.body_lean)
                + Point::new(
                    0.0,
                    p.body_lift + p.shoulder_lift + p.body_squash * 8.0 - p.breath * 0.4
                        + 0.8 * frame.land_bump[paw] * motion,
                );
            let mut arm = self.arm(paw);
            let typing = arm.moving || arm.holding.is_some() || t < arm.typing_until;
            let mut hover_target = 0.0;
            if arm.moving {
                let u = clamp((t - arm.t0) / arm.dur, 0.0, 1.0);
                arm.pos = Point::lerp(arm.from, arm.to, smoothstep(u))
                    - Point::new(0.0, (PI * u).sin() * arm.lift);
                if u >= 1.0 {
                    arm.moving = false;
                    arm.pos = arm.to;
                    if let Some(code) = arm.pending_code {
                        self.land(code, paw, &mut arm, ctx);
                    }
                    arm.pending_code = None;
                }
                arm.free.set_value(arm.pos);
            } else if typing {
                // Down on the key for a beat, then lifted (toes curled) until the next tap. A held
                // key keeps the paw down.
                hover_target = if arm.holding.is_none() && t - arm.landed_at > 0.06 {
                    1.0
                } else {
                    0.0
                };
                arm.tremble *= (-dtf * 14.0).exp();
                arm.pos = arm.to
                    + Point::new(
                        0.0,
                        (t * 90.0).sin() * arm.tremble * 0.8 - 6.0 * arm.hover.value,
                    );
                arm.free.set_value(arm.pos);
            } else {
                let mut desired = frame.rest_paws[paw].unwrap_or(if paw == Paw::Left {
                    ctx.layout.rest_paw_l
                } else {
                    ctx.layout.rest_paw_r
                });
                if let Some((point, weight)) = frame.paw_pulls[paw] {
                    desired = Point::lerp(desired, point, clamp(weight, 0.0, 1.0));
                }
                arm.free.set_target(desired);
                arm.free.set_half_life(self.free_paws.half_life);
                arm.free.step(dtf);
                arm.pos = arm.free.value();
            }
            arm.press.target = 0.0;
            arm.press.step(dtf);
            arm.hover.target = hover_target;
            arm.hover.step(dtf);
            let leg = ForelegSolver::solve(shoulder, arm.pos, paw, &ctx.layout.foreleg);
            let pp = PawPose {
                target: leg.paw,
                shoulder,
                elbow: leg.elbow,
                press: arm.press.value,
            };
            if paw == Paw::Left {
                p.paw_l = pp;
            } else {
                p.paw_r = pp;
            }
            self.arms[paw] = Some(arm);
        }
        frame.pose = p;

        // Key visuals.
        self.keys
            .retain(|_, v| v.release_at.map(|r| t < r + 0.5).unwrap_or(true));
        let mut pressed: Vec<KeyCode> = self
            .keys
            .iter()
            .filter_map(|(&code, v)| {
                if let Some(r) = v.release_at {
                    return if t <= r + 1e-9 { Some(code) } else { None };
                }
                if v.holding || t - v.down_at < 0.4 {
                    Some(code)
                } else {
                    None
                }
            })
            .collect();
        pressed.sort();
        frame.pressed_keys = pressed;
        frame.landed_keys = self.landed_keys.clone();
    }
}
