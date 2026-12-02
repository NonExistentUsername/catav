//! `Modules/Battery/BatteryModes.swift`.

use super::battery_fact::Battery;
use crate::animation::animation_layer::PawPair;
use crate::animation::pose::Pose;
use crate::behavior::modes::common_strategies::{HoldOffActivities, NeutralPose};
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_traits::{StatusText, UsesActivities, UsesPose};
use crate::behavior::modes::mode_tree::{Entry, ModeSpec};
use crate::behavior::modes::priority::Rank;
use crate::behavior::modes::strategies::{PoseContext, PoseStrategy, When};
use crate::geom::Point;

impl Mode {
    pub const BATTERY_LOW: Mode = Mode::new("batteryLow");
    pub const BATTERY_FLAT: Mode = Mode::new("batteryFlat");
}

impl ModeSpec {
    /// Low battery, while the person isn't typing: ears droop, eyes half-lidded.
    pub fn battery_low() -> ModeSpec {
        ModeSpec::new(Mode::BATTERY_LOW)
            .with_parent(Mode::RESTING)
            .with_traits(vec![
                UsesPose::new(BatteryLowPose).into(),
                StatusText::new("Low on battery").into(),
            ])
            .with_entries(vec![Entry::ranked(
                When::new("BatteryLow", |f, _| f.fact::<Battery>().low()),
                Rank::AMBIENT.below(&[
                    Mode::DROWSY,
                    Mode::LISTENING,
                    Mode::LISTENING_WITH_HEADPHONES,
                ]),
            )])
    }

    /// Nearly empty, while the person isn't typing: flat on the keyboard's edge.
    pub fn battery_flat() -> ModeSpec {
        ModeSpec::new(Mode::BATTERY_FLAT)
            .with_parent(Mode::RESTING)
            .with_traits(vec![
                UsesActivities::new(HoldOffActivities::new(false)).into(),
                UsesPose::new(BatteryFlatPose).into(),
                StatusText::new("Nearly out of battery").into(),
            ])
            .with_entries(vec![Entry::ranked(
                When::new("BatteryNearlyEmpty", |f, _| {
                    f.fact::<Battery>().nearly_empty()
                }),
                Rank::AMBIENT.above(&[
                    Mode::DROWSY,
                    Mode::LISTENING,
                    Mode::LISTENING_WITH_HEADPHONES,
                    Mode::BATTERY_LOW,
                ]),
            )])
    }
}

/// Drooping: ears out and down, lids half closed, the head a little lower.
#[derive(Clone, Copy, Debug)]
pub struct BatteryLowPose;

impl PoseStrategy for BatteryLowPose {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        let (mut b, paws) = NeutralPose.base_pose(ctx);
        b.ear_l = 0.35;
        b.ear_r = 0.35;
        b.eye_open = 0.6;
        b.lid_tilt = 0.12;
        b.head_offset.dy = 1.5;
        (b, paws)
    }
}

/// Flat out: the body sunk and squashed onto the keyboard's edge, the head down, lids low.
#[derive(Clone, Copy, Debug)]
pub struct BatteryFlatPose;

impl PoseStrategy for BatteryFlatPose {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        let (mut b, paws) = NeutralPose.base_pose(ctx);
        b.body_lift = 6.0;
        b.body_squash = 0.25;
        b.head_offset.dy = 8.0;
        b.eye_open = 0.45;
        b.ear_l = 0.4;
        b.ear_r = 0.4;
        b.lid_tilt = 0.15;
        (b, paws)
    }
}
