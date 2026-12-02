//! `Animation/Layers/ZzzLayer.swift`.

use crate::animation::animation_layer::{AnimationContext, AnimationFrame, AnimationLayer};
use crate::behavior::modes::mode_tree::ResolvedMode;
use crate::behavior::modes::r#trait::Trait;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Zzz {
    pub after: Option<f64>,
}

impl Zzz {
    pub const fn new(after: Option<f64>) -> Zzz {
        Zzz { after }
    }
}

impl Trait for Zzz {
    fn standard() -> Zzz {
        Zzz::new(None)
    }
}

/// Shows the sleep letters once the mode has lasted its `Zzz` delay.
#[derive(Clone, Debug)]
pub struct ZzzLayer {
    zzz: Zzz,
}

impl Default for ZzzLayer {
    fn default() -> ZzzLayer {
        ZzzLayer {
            zzz: Zzz::standard(),
        }
    }
}

impl AnimationLayer for ZzzLayer {
    fn enter(
        &mut self,
        mode: &ResolvedMode,
        _previous: &ResolvedMode,
        _ctx: &mut AnimationContext,
    ) {
        self.zzz = mode.get::<Zzz>();
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        frame.pose.zzz = self
            .zzz
            .after
            .map(|after| ctx.now - ctx.mode_since > after)
            .unwrap_or(false);
    }
}
