//! `Modules/Reactions/ShortcutRules.swift`.

use super::reactions_module::ReactionsModule;
use super::shortcuts::{Shortcut, Shortcuts};
use crate::behavior::gesture::Gesture;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::reactions::reaction_rule::ReactionRule;
use crate::behavior::senses::stimulus::{KeyInput, Stimulus};

/// ⌘C or ⌘X: the cat picks up a glowing chip (none already held; at most once every 3 s); ⌘V pats
/// it down, or gives a small pat with nothing held (at most every 3 s). Ctrl on the desktop
/// (`BrainConfig::shortcut_modifier`).
#[derive(Clone, Copy, Debug)]
pub struct CopyPasteRule;

impl ReactionRule for CopyPasteRule {
    fn gestures(&self) -> Vec<Gesture> {
        vec![
            Gesture::pick_up_chip(),
            Gesture::pat_chip(),
            Gesture::small_pat(),
        ]
    }

    fn react(&self, stimulus: &dyn Stimulus, facts: &BrainFacts, t: f64) -> Option<Gesture> {
        let key = stimulus.get::<KeyInput>()?;
        if !facts.config.modules.get(ReactionsModule::COPY_PASTE) {
            return None;
        }
        let s = facts.fact::<Shortcuts>();
        match Shortcut::new(key, facts.config.shortcut_modifier) {
            Shortcut::Copy => s.picks_up(t).then(Gesture::pick_up_chip),
            Shortcut::Paste => {
                if s.holding_chip(t) {
                    Some(Gesture::pat_chip())
                } else {
                    s.pats(t).then(Gesture::small_pat)
                }
            }
            _ => None,
        }
    }
}

/// ⌘S: a paw stamp on the keyboard's edge, at most once every 10 s.
#[derive(Clone, Copy, Debug)]
pub struct SaveRule;

impl ReactionRule for SaveRule {
    fn gestures(&self) -> Vec<Gesture> {
        vec![Gesture::save_stamp()]
    }

    fn react(&self, stimulus: &dyn Stimulus, facts: &BrainFacts, t: f64) -> Option<Gesture> {
        let key = stimulus.get::<KeyInput>()?;
        if !facts.config.modules.get(ReactionsModule::SAVE)
            || Shortcut::new(key, facts.config.shortcut_modifier) != Shortcut::Save
            || !facts.fact::<Shortcuts>().stamps(t)
        {
            return None;
        }
        Some(Gesture::save_stamp())
    }
}

/// A key auto-repeating for a second: the cat leans on it (at most once every 10 minutes).
#[derive(Clone, Copy, Debug)]
pub struct HeldKeyRule;

impl ReactionRule for HeldKeyRule {
    fn gestures(&self) -> Vec<Gesture> {
        vec![Gesture::lean_on_key()]
    }

    fn tick(&self, facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        facts
            .fact::<Shortcuts>()
            .lean_now
            .then(Gesture::lean_on_key)
    }
}

/// Letters in Caps Lock: "why are we shouting?", once per burst (again after 5 s without letters).
#[derive(Clone, Copy, Debug)]
pub struct CapsShoutRule;

impl ReactionRule for CapsShoutRule {
    fn gestures(&self) -> Vec<Gesture> {
        vec![Gesture::caps_shout()]
    }

    fn react(&self, stimulus: &dyn Stimulus, facts: &BrainFacts, t: f64) -> Option<Gesture> {
        let key = stimulus.get::<KeyInput>()?;
        if !facts.config.modules.get(ReactionsModule::CAPS_LOCK)
            || Shortcut::new(key, facts.config.shortcut_modifier) != Shortcut::CapsLetter
            || !facts.fact::<Shortcuts>().shouts(t)
        {
            return None;
        }
        Some(Gesture::caps_shout())
    }
}
