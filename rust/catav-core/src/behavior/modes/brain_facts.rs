//! `Behavior/Modes/BrainFacts.swift`.

use crate::behavior::cat_brain::{BrainConfig, CatBrain};
use crate::behavior::module::ModuleID;
use crate::behavior::reactions::attention_budget::AttentionBudget;
use crate::behavior::typing_metrics::TypingMetrics;
use crate::geom::Point;
use crate::random;
use std::any::{Any, TypeId};
use std::collections::{BTreeSet, HashMap};
use std::ops::RangeInclusive;
use std::sync::Arc;

/// When the current activity ends and when the next may start.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ActivityClock {
    pub activity_until: f64,
    pub next_activity_at: f64,
}

impl ActivityClock {
    pub fn new(next_activity_at: f64) -> ActivityClock {
        ActivityClock {
            activity_until: -f64::INFINITY,
            next_activity_at,
        }
    }
}

/// The break reminder's session timing (continuous typing → a stretch nudge).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct BreakReminder {
    pub session_start: Option<f64>,
    pub nudge_start: Option<f64>,
    pub nudged_this_session: bool,
}

impl BreakReminder {
    pub fn new() -> BreakReminder {
        BreakReminder::default()
    }

    /// A key arrived at `t`; `last_key_at` is the previous key's time (not yet updated).
    pub fn note_key(&mut self, t: f64, last_key_at: f64) {
        if self.session_start.is_none() || t - last_key_at >= CatBrain::BREAK_GAP {
            self.session_start = Some(t);
            self.nudged_this_session = false;
        }
    }

    /// True while a nudge is due or showing. Starts and ends nudges as time passes.
    pub fn update(&mut self, t: f64, last_key_at: f64, limit: Option<f64>) -> bool {
        let Some(limit) = limit else {
            self.nudge_start = None;
            return false;
        };
        if let Some(start) = self.nudge_start {
            if t - start >= CatBrain::BREAK_NUDGE_LENGTH
                || t - last_key_at >= CatBrain::BREAK_END_PAUSE
            {
                self.nudge_start = None;
                self.session_start = None;
                self.nudged_this_session = false;
                return false;
            }
            return true;
        }
        if let Some(s) = self.session_start
            && !self.nudged_this_session
            && t - s >= limit
            && t - last_key_at < CatBrain::BREAK_GAP
        {
            self.nudge_start = Some(t);
            self.nudged_this_session = true;
            return true;
        }
        false
    }
}

/// A typed fact a module keeps on `BrainFacts` without editing it.
pub trait Fact: Clone + Send + Sync + 'static {
    fn initial() -> Self;
}

/// Everything the brain knows about the world and itself. Projections keep it current; conditions
/// and brain strategies read it.
#[derive(Clone)]
pub struct BrainFacts {
    pub now: f64,
    /// The cat's seed: every random choice derives from it (`random`), never from the time.
    pub(crate) seed: u64,
    pub last_key_at: f64,
    pub last_input_at: f64,
    pub last_keyboard_at: f64,
    /// Caps Lock is on (from every key's modifiers and the system's reported ones).
    pub caps_lock: bool,
    pub nap_at: Option<f64>,
    pub secure_on: bool,
    pub bedtime: bool,
    pub dragged: bool,
    pub petting_until: f64,
    pub last_stroke_at: f64,
    pub last_pointer: Option<Point>,
    pub last_gaze_target: Option<Point>,
    pub asleep_since: Option<f64>,
    /// Modules that want a sleeping cat up for something of their own (a routine, the New Year
    /// countdown). A call doesn't pick a mode: while any call stands, sleep is held only at `REST`,
    /// so the caller's own mode, ranked above it, takes over (as would any other mode above `REST`
    /// that holds then). Nap Now outranks every call. A module adds its id from its projection while
    /// it needs the cat and removes it after; the brain drops the calls of switched-off modules.
    pub wake_calls: BTreeSet<ModuleID>,
    pub config: BrainConfig,
    pub activity: ActivityClock,
    /// How many ambient reactions the cat may still play (see `AttentionBudget`).
    pub attention: AttentionBudget,
    pub breaks: BreakReminder,
    /// Typing speed and moods (in the zone, delete spree); timestamps only.
    pub metrics: TypingMetrics,
    /// True on the tick a delete spree begins (noticed only while reactions are on).
    pub delete_spree_began: bool,
    modules: HashMap<TypeId, Arc<dyn Any + Send + Sync>>,
}

impl BrainFacts {
    pub fn new(config: BrainConfig, start: f64) -> BrainFacts {
        BrainFacts {
            now: start,
            seed: 0,
            last_key_at: -f64::INFINITY,
            last_input_at: start,
            last_keyboard_at: -f64::INFINITY,
            caps_lock: false,
            nap_at: None,
            secure_on: false,
            bedtime: false,
            dragged: false,
            petting_until: -f64::INFINITY,
            last_stroke_at: -f64::INFINITY,
            last_pointer: None,
            last_gaze_target: None,
            asleep_since: None,
            wake_calls: BTreeSet::new(),
            config,
            activity: ActivityClock::new(start + 4.0),
            attention: AttentionBudget::new(),
            breaks: BreakReminder::new(),
            metrics: TypingMetrics::new(),
            delete_spree_began: false,
            modules: HashMap::new(),
        }
    }

    /// The cat's seed.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// A module's own fact; `F::initial()` until it is set.
    pub fn fact<F: Fact>(&self) -> F {
        self.modules
            .get(&TypeId::of::<F>())
            .and_then(|v| v.downcast_ref::<F>())
            .cloned()
            .unwrap_or_else(F::initial)
    }

    /// Stores a module's own fact.
    pub fn set_fact<F: Fact>(&mut self, value: F) {
        self.modules.insert(TypeId::of::<F>(), Arc::new(value));
    }

    /// A number in `r` for `module`'s `draw`-th choice: a pure function of the cat's seed, the
    /// module and the draw, so a cat with a given seed chooses the same whenever its clock started,
    /// and one module's draws never shift another's. Keep the draw counter in the module's fact.
    pub fn random_with_seed(seed: u64, module: ModuleID, draw: u64, r: RangeInclusive<f64>) -> f64 {
        random::module_draw(seed, module.name(), draw, r)
    }

    /// `random_with_seed` with this cat's seed.
    pub fn random(&self, module: ModuleID, draw: u64, r: RangeInclusive<f64>) -> f64 {
        Self::random_with_seed(self.seed, module, draw, r)
    }
}
