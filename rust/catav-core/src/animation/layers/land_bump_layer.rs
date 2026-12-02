//! `Animation/Layers/LandBumpLayer.swift`.

use crate::animation::animation_layer::{
    AnimationContext, AnimationFrame, AnimationLayer, PawLanding, PawPair,
};
use crate::behavior::paw_planner::Paw;
use crate::math::min;
use crate::rig::spring::Spring;

/// Each paw landing bumps the head down a little; how much each paw still bumps goes to
/// `frame.land_bump` (the paws layer drops that shoulder by it).
#[derive(Clone, Debug)]
pub struct LandBumpLayer {
    land_bump: PawPair<Option<Spring>>,
}

impl Default for LandBumpLayer {
    fn default() -> LandBumpLayer {
        LandBumpLayer {
            land_bump: PawPair::new(
                Some(Spring::new(0.0, None, 0.07)),
                Some(Spring::new(0.0, None, 0.07)),
            ),
        }
    }
}

impl AnimationLayer for LandBumpLayer {
    fn paw_landed(&mut self, landing: &PawLanding, _ctx: &mut AnimationContext) {
        if let Some(b) = &mut self.land_bump[landing.paw] {
            b.value = 1.0;
        }
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        let mut bump_total = 0.0;
        for paw in Paw::ALL {
            let mut b = self.land_bump[paw].expect("both paws have a bump");
            b.target = 0.0;
            b.step(ctx.dt);
            self.land_bump[paw] = Some(b);
            bump_total += b.value;
            frame.land_bump[paw] = b.value;
        }
        frame.pose.head_offset.dy += 0.35 * min(bump_total, 1.0) * ctx.motion();
    }
}
