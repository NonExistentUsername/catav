//! `Behavior/CatBrain.swift`.

use super::activity::Activity;
use super::activity_engine::ActivityEngine;
use super::behavior_catalog::BehaviorCatalog;
use super::decision::{Decision, HoldReason};
use super::gesture::Gesture;
use super::key_mirror::{KeyMirror, PawCommand};
use super::modes::brain_facts::BrainFacts;
use super::modes::mode::Mode;
use super::modes::mode_traits::{Purrs, ShowsFocus, UsesActivities, UsesGaze, UsesLifecycle};
use super::modes::mode_tree::ResolvedMode;
use super::modes::priority::Priority;
use super::modes::strategies::{ActivityStrategy, BrainEffect, GazeStrategy, ModeLifecycle};
use super::module::ModuleID;
use super::module_settings::ModuleSettings;
use super::props::{Prop, PropState};
use super::reactions::reaction_rule::ReactionRule;
use super::senses::projection::Projection;
use super::senses::stimulus::{ActivityStarted, Stimulus};
use crate::geom::Point;
use crate::input::key_event::ModifierSet;
use crate::keyboard::keyboard_geometry::KeyboardGeometry;
use crate::math::max;
use crate::modules::break_reminders::break_reminders_module::BreakRemindersModule;
use crate::modules::reactions::reactions_module::ReactionsModule;
use crate::modules::sleep::sleep_module::SleepModule;
use crate::platform::Platform;
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gaze {
    /// A point on the keyboard, in keyboard units.
    Keyboard(Point),
    /// The mouse pointer, in canvas units.
    Pointer(Point),
    /// Looking straight out of the screen at the person.
    User,
    None,
}

#[derive(Clone, PartialEq, Debug)]
pub struct BrainConfig {
    /// The module switches and option values; empty = everything at its default.
    pub modules: ModuleSettings,
    pub mirroring_paused: bool,
    /// What Copy, Paste and Save are typed with (one modifier): ⌘, as on the Mac, unless the
    /// shell says otherwise (Ctrl on Windows and Linux, `Platform::shortcut_modifier`).
    pub shortcut_modifier: ModifierSet,
}

impl Default for BrainConfig {
    fn default() -> BrainConfig {
        BrainConfig {
            modules: ModuleSettings::default(),
            mirroring_paused: false,
            shortcut_modifier: ModifierSet::COMMAND,
        }
    }
}

impl BrainConfig {
    pub fn new() -> BrainConfig {
        BrainConfig::default()
    }

    /// The default config on `platform`: its shortcut modifier (`new()` is the Mac's).
    pub fn for_platform(platform: Platform) -> BrainConfig {
        BrainConfig {
            shortcut_modifier: platform.shortcut_modifier(),
            ..BrainConfig::default()
        }
    }

    /// Sleep › "Fall asleep after".
    pub fn sleep_delay(&self) -> f64 {
        self.modules.get(SleepModule::FALL_ASLEEP_AFTER)
    }

    pub fn set_sleep_delay(&mut self, v: f64) {
        self.modules.set(SleepModule::FALL_ASLEEP_AFTER, v);
    }

    /// The Reactions switch (Swift's `isOn(ReactionsModule())`).
    pub fn reactions_enabled(&self) -> bool {
        self.modules.is_on(&ReactionsModule)
    }

    pub fn set_reactions_enabled(&mut self, on: bool) {
        self.modules.set_on(ModuleID::REACTIONS, on);
    }

    /// Continuous typing before a break nudge; `None` = off. The Break reminders switch (Swift's
    /// `isOn(BreakRemindersModule())`) and its "Every".
    pub fn break_reminder(&self) -> Option<f64> {
        if self.modules.is_on(&BreakRemindersModule) {
            Some(self.modules.get(BreakRemindersModule::EVERY))
        } else {
            None
        }
    }

    pub fn set_break_reminder(&mut self, v: Option<f64>) {
        self.modules.set_on(ModuleID::BREAK_REMINDERS, v.is_some());
        if let Some(v) = v {
            self.modules.set(BreakRemindersModule::EVERY, v);
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct BrainOutput {
    pub mode: Mode,
    /// One-shot: set on the tick an activity starts.
    pub started_activity: Option<Activity>,
    /// One-shot gestures.
    pub gestures: Vec<Gesture>,
    /// One-shot paw commands, in the order the keys arrived.
    pub paw_commands: Vec<PawCommand>,
    pub gaze: Gaze,
    pub in_zone: bool,
    pub purring: bool,
    /// What the brain decided this tick, and why; empty unless tracing.
    pub decisions: Vec<Decision>,
    /// Objects beside the cat this tick (from the catalog's props).
    pub props: Vec<PropState>,
}

/// `mode`'s strategies, looked up when the mode changes.
#[derive(Clone)]
struct Strategies {
    lifecycle: Arc<dyn ModeLifecycle>,
    activities: Arc<dyn ActivityStrategy>,
    gaze: Arc<dyn GazeStrategy>,
    purrs: bool,
    shows_focus: bool,
}

impl Strategies {
    fn new(mode: &ResolvedMode) -> Strategies {
        Strategies {
            lifecycle: mode.get::<UsesLifecycle>().strategy,
            activities: mode.get::<UsesActivities>().strategy,
            gaze: mode.get::<UsesGaze>().strategy,
            purrs: mode.get::<Purrs>().on,
            shows_focus: mode.get::<ShowsFocus>().on,
        }
    }
}

/// The cat's behavior: turns stimuli and time into a mode and one-shot events.
/// Pure logic with explicit time, so it can be tested with a fake clock. Orchestration only: key
/// mirroring, activities, projections and reaction rules each do their own part.
pub struct CatBrain {
    mode: Mode,
    /// The modes and transitions this brain runs.
    catalog: Arc<BehaviorCatalog>,
    state: Strategies,
    /// Read-only outside the brain (tests check what projections stored).
    facts: BrainFacts,
    /// The catalog's projections, with their own state (each brain keeps its own copy).
    projections: Vec<Box<dyn Projection>>,
    /// The switchable modules that are off: their transitions are skipped (set with the config).
    off: BTreeSet<ModuleID>,
    /// The catalog's reaction rules of modules that are on, asked in order.
    reactions: Vec<Arc<dyn ReactionRule>>,
    /// The catalog's props of modules that are on, asked in order.
    props: Vec<Arc<dyn Prop>>,
    key_mirror: KeyMirror,
    activity_engine: ActivityEngine,
    pending_gestures: Vec<Gesture>,
    pending_decisions: Vec<Decision>,
    /// Records each tick's decisions in `BrainOutput::decisions` ("why did the cat do that?").
    pub tracing: bool,
}

impl CatBrain {
    pub const TYPING_WINDOW: f64 = 1.5;
    pub const COVER_WINDOW: f64 = 3.0;
    pub const BREAK_GAP: f64 = 120.0;
    pub const BREAK_END_PAUSE: f64 = 60.0;
    pub const BREAK_NUDGE_LENGTH: f64 = 30.0;
    pub const PETTING_LINGER: f64 = 1.2;
    /// Backstop, like the key mirror's: a brain that isn't being ticked keeps only the newest gestures.
    pub(crate) const MAX_PENDING_GESTURES: usize = KeyMirror::MAX_PENDING_COMMANDS;

    pub fn new(
        geometry: KeyboardGeometry,
        config: BrainConfig,
        seed: u64,
        start: f64,
        catalog: Arc<BehaviorCatalog>,
    ) -> CatBrain {
        let state = Strategies::new(catalog.modes().resolved(Mode::IDLE));
        let mut facts = BrainFacts::new(config, start);
        facts.seed = seed;
        let projections = catalog.projections().to_vec();
        let activity_engine = ActivityEngine::new(seed, catalog.activities().to_vec());
        let mut brain = CatBrain {
            mode: Mode::IDLE,
            catalog,
            state,
            facts,
            projections,
            off: BTreeSet::new(),
            reactions: vec![],
            props: vec![],
            key_mirror: KeyMirror::new(geometry),
            activity_engine,
            pending_gestures: vec![],
            pending_decisions: vec![],
            tracing: false,
        };
        brain.apply_switches();
        brain
    }

    pub fn config(&self) -> &BrainConfig {
        &self.facts.config
    }

    /// Takes the new switches at once: see `apply_switches`.
    pub fn set_config(&mut self, config: BrainConfig) {
        self.facts.config = config;
        self.apply_switches();
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The modes and transitions this brain runs.
    pub fn catalog(&self) -> &Arc<BehaviorCatalog> {
        &self.catalog
    }

    /// What the brain knows (tests check what projections stored).
    pub fn facts(&self) -> &BrainFacts {
        &self.facts
    }

    pub fn geometry(&self) -> &KeyboardGeometry {
        self.key_mirror.geometry()
    }

    pub fn set_geometry(&mut self, geometry: KeyboardGeometry) {
        self.key_mirror.set_geometry(geometry);
    }

    /// Switches filter what starts, never what's in progress: an off module's moods aren't entered
    /// (a cat in one leaves), its activities aren't picked, its rules are silent and its props go.
    /// Its projections keep running, so turning it back on resumes where it was.
    ///
    /// The catalog's availability is the config's too: a feature this computer can't serve reads
    /// as off to every part of the brain, whatever settings the shell passed.
    fn apply_switches(&mut self) {
        if self.facts.config.modules.availability() != self.catalog.availability() {
            let availability = self.catalog.availability().clone();
            self.facts.config.modules.set_availability(availability);
        }
        let config = &self.facts.config;
        self.off = self
            .catalog
            .modules()
            .iter()
            .filter(|m| m.switchable() && !config.modules.is_on(m.as_ref()))
            .map(|m| m.id())
            .collect();
        let owners = self.catalog.owners();
        self.reactions = self
            .catalog
            .reactions()
            .iter()
            .zip(&owners.reactions)
            .filter(|(_, owner)| !self.off.contains(*owner))
            .map(|(rule, _)| rule.clone())
            .collect();
        self.props = self
            .catalog
            .props()
            .iter()
            .zip(&owners.props)
            .filter(|(_, owner)| !self.off.contains(*owner))
            .map(|(prop, _)| prop.clone())
            .collect();
        let excluded: Vec<Activity> = self
            .catalog
            .activities()
            .iter()
            .filter(|a| self.off.contains(&self.catalog.owner_of_activity(a)))
            .cloned()
            .collect();
        self.activity_engine.set_excluded(excluded);
    }

    // MARK: Inputs

    /// The one door in. Reaction rules, key mirroring and the activity engine see the stimulus first,
    /// against the facts as they were (a landing needs a drag in progress; Secure Input releases holds
    /// only as it turns on); then each projection updates the facts, in catalog order.
    pub fn receive(&mut self, stimulus: &dyn Stimulus, t: f64) {
        for i in 0..self.reactions.len() {
            let rule = self.reactions[i].clone();
            if let Some(g) = rule.react(stimulus, &self.facts, t) {
                self.offer(g, rule.name(), t);
            }
        }
        self.key_mirror.receive(stimulus, &mut self.facts);
        self.activity_engine.receive(stimulus);
        for p in &mut self.projections {
            p.receive(stimulus, &mut self.facts, t);
        }
    }

    // MARK: Tick

    pub fn tick(&mut self, t: f64) -> BrainOutput {
        self.facts.now = max(self.facts.now, t);
        for p in &mut self.projections {
            p.tick(&mut self.facts, t);
        }
        // A switched-off module can't call the cat up, whatever its projection (still running) left.
        if !self.off.is_empty() && !self.facts.wake_calls.is_empty() {
            let off = &self.off;
            self.facts.wake_calls.retain(|m| !off.contains(m));
        }
        let winner = self
            .catalog
            .modes()
            .winning_transition(self.mode, &self.facts, t, &self.off)
            .map(|w| (w.to, w.priority, w.when.clone()));
        let mut next = winner.as_ref().map(|w| w.0).unwrap_or(self.mode);
        if next != self.mode
            && let Some((_, priority, when)) = winner
        {
            let from = self.mode;
            self.note(|| Decision::ModeChanged {
                from,
                to: next,
                priority,
                condition: when.name(),
            });
            let effects = self.state.lifecycle.will_exit(next, &mut self.facts, t);
            self.perform(effects, t);
            self.state = Strategies::new(self.catalog.modes().resolved(next));
            let effects = self
                .state
                .lifecycle
                .did_enter(self.mode, &mut self.facts, t);
            self.perform(effects, t);
        }
        if self.state.activities.cancels_current_activity() {
            self.facts.activity.activity_until = -f64::INFINITY;
        }

        let (redirected, started, requested) = self.activity_engine.tick(
            self.state.lifecycle.as_ref(),
            self.state.activities.as_ref(),
            &mut self.facts,
            t,
        );
        if let (Some(redirected), Some(started)) = (redirected, &started) {
            let by = started.clone();
            self.note(|| Decision::Redirected { to: redirected, by });
            next = redirected;
            self.state = Strategies::new(self.catalog.modes().resolved(next));
        }
        if let Some(started) = &started {
            let activity = started.clone();
            self.note(|| Decision::ActivityStarted {
                activity,
                requested,
            });
            self.receive(
                &ActivityStarted {
                    activity: started.clone(),
                },
                t,
            );
        }

        self.mode = next;
        let in_zone = self.config().reactions_enabled() && self.facts.metrics.in_zone(t);
        for i in 0..self.reactions.len() {
            let rule = self.reactions[i].clone();
            if let Some(g) = rule.tick(&self.facts, t) {
                self.offer(g, rule.name(), t);
            }
        }

        let gestures = std::mem::take(&mut self.pending_gestures);
        let paw_commands = self.key_mirror.drain();
        let gaze = self.state.gaze.gaze(&self.facts);
        let decisions = std::mem::take(&mut self.pending_decisions);
        let props = self
            .props
            .iter()
            .filter_map(|p| {
                p.state(&self.facts, t).map(|fill| PropState {
                    id: p.id(),
                    fill,
                    variant: p.variant(&self.facts, t),
                })
            })
            .collect();
        BrainOutput {
            mode: next,
            started_activity: started,
            gestures,
            paw_commands,
            gaze,
            in_zone: in_zone && self.state.shows_focus,
            purring: self.state.purrs,
            decisions,
            props,
        }
    }

    /// A rule's gesture: played if admitted, otherwise held back (and traced either way).
    fn offer(&mut self, g: Gesture, by: &'static str, t: f64) {
        if let Some(reason) = self.hold_reason(&g, t) {
            self.note(|| Decision::GestureHeldBack {
                gesture: g.clone(),
                by,
                reason,
            });
        } else {
            self.note(|| Decision::GesturePlayed {
                gesture: g.clone(),
                by,
            });
            self.queue(g);
        }
    }

    /// Records a decision; the closure keeps tracing free when it's off.
    fn note(&mut self, decision: impl FnOnce() -> Decision) {
        if self.tracing {
            self.pending_decisions.push(decision());
        }
    }

    /// Ambient reactions wait while the person types and spend from the attention budget.
    fn hold_reason(&mut self, g: &Gesture, t: f64) -> Option<HoldReason> {
        if g.priority >= Priority::AMBIENT + 50 {
            return None; // the whole ambient band (±50) and below
        }
        if t - self.facts.last_key_at < Self::TYPING_WINDOW {
            return Some(HoldReason::Typing);
        }
        if self.facts.attention.spend(t) {
            None
        } else {
            Some(HoldReason::Budget)
        }
    }

    fn queue(&mut self, g: Gesture) {
        self.pending_gestures.push(g);
        if self.pending_gestures.len() > Self::MAX_PENDING_GESTURES {
            let excess = self.pending_gestures.len() - Self::MAX_PENDING_GESTURES;
            self.pending_gestures.drain(..excess);
        }
    }

    fn perform(&mut self, effects: Vec<BrainEffect>, t: f64) {
        for effect in effects {
            match effect {
                BrainEffect::GestureFirst(r) => {
                    let gesture = r.clone();
                    self.note(|| Decision::GesturePlayed {
                        gesture,
                        by: "lifecycle",
                    });
                    self.pending_gestures.insert(0, r);
                }
                BrainEffect::CancelCurrentActivity => {
                    self.facts.activity.activity_until = -f64::INFINITY;
                }
                BrainEffect::ReleaseAllHolds => self.key_mirror.release_all_holds(),
                BrainEffect::RescheduleActivities => {
                    self.facts.activity.next_activity_at =
                        t + self.activity_engine.interval(self.facts.bedtime);
                }
            }
        }
    }
}

/// `ReviewFixTests.swift`'s two backstop tests (C2): they read the crate-private caps.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::behavior::senses::stimulus::KeyInput;
    use crate::input::key_event::KeyEventKind;
    use crate::keyboard::key_code::KeyCode;
    use crate::keyboard::keyboard_geometry::PhysicalLayout;

    fn brain() -> CatBrain {
        CatBrain::new(
            KeyboardGeometry::make(PhysicalLayout::Ansi),
            BrainConfig::new(),
            1,
            0.0,
            BehaviorCatalog::standard(),
        )
    }

    // C2 backstop: a brain that isn't ticking must not grow without bound.
    #[test]
    fn pending_commands_are_capped() {
        let mut b = brain();
        for i in 0..20_000 {
            let mut k = KeyInput::new(KeyEventKind::Down, KeyCode::A);
            k.types_text = true;
            b.receive(&k, (i as f64) * 0.001);
        }
        assert!(b.tick(30.0).paw_commands.len() <= KeyMirror::MAX_PENDING_COMMANDS);
    }

    #[test]
    fn pending_gestures_are_capped() {
        let mut b = brain();
        for i in 0..20_000 {
            b.receive(
                &KeyInput::new(KeyEventKind::Down, KeyCode::RETURN),
                (i as f64) * 0.001,
            );
        }
        assert_eq!(b.tick(30.0).gestures.len(), CatBrain::MAX_PENDING_GESTURES);
    }
}
