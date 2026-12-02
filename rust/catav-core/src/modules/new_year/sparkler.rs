//! `Modules/NewYear/Sparkler.swift`: the activity and the prop's logic (`SparklerDrawing` is
//! phase 2).

use super::new_year_fact::NewYearFact;
use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel, PoseChannel::*};
use crate::behavior::activity::Activity;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};
use crate::geom::Point;
use std::sync::LazyLock;

static HOLD_SPARKLER: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "holdSparkler",
        0.0,
        0.0,
        ClipSpec::new("holdSparkler", false, |a| {
            let up: &[(PoseChannel, f64)] = &[
                (PawRWeight, 1.0),
                (EyeOpen, 0.12),
                (EyeSmile, 0.3),
                (EarL, -0.12),
                (EarR, -0.12),
                (GazeX, 0.35),
                (GazeY, -0.35),
                (HeadTilt, 0.04),
            ];
            let mut keys = vec![
                ClipKey::new(0.0, &[]),
                ClipKey::new(0.6, up).paw_r(a.paw_r(124.0, 86.0)),
            ];
            let circle = [
                Point::new(127.0, 83.0),
                Point::new(122.0, 84.5),
                Point::new(125.5, 88.0),
                Point::new(121.5, 87.0),
            ];
            let mut t = 1.4;
            let mut i = 0;
            while t < 9.2 {
                let p = circle[i % 4];
                keys.push(ClipKey::new(t, up).paw_r(a.paw_r(p.x, p.y)));
                t += 0.8;
                i += 1;
            }
            keys.push(ClipKey::new(9.4, up).paw_r(a.paw_r(124.0, 86.0)));
            keys.push(ClipKey::new(10.0, &[]));
            Clip::new(10.0, keys)
        }),
    )
});

impl Activity {
    /// At midnight the cat holds up a sparkler for 10 s, waving it in small circles, eyes bright.
    /// Only the New Year's Eve mood starts it.
    pub fn hold_sparkler() -> Activity {
        HOLD_SPARKLER.clone()
    }
}

impl PropID {
    pub const SPARKLER: PropID = PropID::new("sparkler");
}

/// The sparkler, in the right paw while the cat holds it: until its 10 s are up, or the moment the
/// activity is cut (typing, Nap Now, being picked up all end the current activity).
#[derive(Clone, Copy, Debug)]
pub struct Sparkler;

impl Prop for Sparkler {
    fn id(&self) -> PropID {
        PropID::SPARKLER
    }

    fn state(&self, facts: &BrainFacts, t: f64) -> Option<f64> {
        if facts.fact::<NewYearFact>().sparkler_until > t && facts.activity.activity_until > t {
            Some(1.0)
        } else {
            None
        }
    }
}
