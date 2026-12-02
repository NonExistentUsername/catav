//! `Behavior/KeyMirror.swift`.

use super::modes::brain_facts::BrainFacts;
use super::paw_planner::{Paw, PawPlanner};
use super::senses::stimulus::{
    KeyInput, ModifiersReported, SecureInputChanged, Stimulus, TransientInputReset,
};
use crate::geom::Point;
use crate::input::key_event::{KeyEventKind, ModifierSet};
use crate::keyboard::key_code::{KeyCode, KeyRole, ModifierKind};
use crate::keyboard::keyboard_geometry::KeyboardGeometry;
use std::collections::HashMap;

/// What a paw does for a key, queued by the key mirror and handed out each tick.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PawCommand {
    /// `target` is in keyboard units (u).
    Press {
        paw: Paw,
        target: Point,
        hold: bool,
        is_return: bool,
        code: KeyCode,
    },
    Release {
        paw: Paw,
        code: KeyCode,
    },
}

/// Mirrors keys onto the paws: which paw presses each key, which keys are held, and the paw
/// commands queued for the next tick.
#[derive(Clone, Debug)]
pub(crate) struct KeyMirror {
    planner: PawPlanner,
    pending_commands: Vec<PawCommand>,
    pressed_by: HashMap<KeyCode, Paw>,
}

impl KeyMirror {
    /// Backstop so a brain that isn't being ticked can't grow without bound.
    pub(crate) const MAX_PENDING_COMMANDS: usize = 64;

    pub(crate) fn new(geometry: KeyboardGeometry) -> KeyMirror {
        KeyMirror {
            planner: PawPlanner::new(geometry),
            pending_commands: vec![],
            pressed_by: HashMap::new(),
        }
    }

    pub(crate) fn geometry(&self) -> &KeyboardGeometry {
        self.planner.geometry()
    }

    pub(crate) fn set_geometry(&mut self, geometry: KeyboardGeometry) {
        self.planner = PawPlanner::new(geometry);
        self.pressed_by.clear();
    }

    /// Sees the facts as they were (Secure Input releases holds only as it turns on); a press
    /// sets `last_gaze_target`.
    pub(crate) fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts) {
        if let Some(key) = stimulus.get::<KeyInput>() {
            self.mirror(key, facts);
        } else if let Some(reported) = stimulus.get::<ModifiersReported>() {
            self.reconcile(reported.modifiers, None);
        } else if stimulus.get::<TransientInputReset>().is_some() {
            self.pending_commands.clear();
            self.release_all_holds();
        } else if let Some(secure) = stimulus.get::<SecureInputChanged>()
            && secure.on
            && !facts.secure_on
        {
            self.release_all_holds();
        }
    }

    /// The commands queued since the last drain, in the order the keys arrived.
    pub(crate) fn drain(&mut self) -> Vec<PawCommand> {
        std::mem::take(&mut self.pending_commands)
    }

    pub(crate) fn release_all_holds(&mut self) {
        let held = self.planner.held();
        for paw in Paw::ALL {
            if let Some(code) = held[paw] {
                self.enqueue(PawCommand::Release { paw, code });
                self.pressed_by.remove(&code);
            }
        }
        self.planner.release_all();
    }

    /// Paw commands for a key: first releases held modifiers its flags say are up.
    fn mirror(&mut self, key: &KeyInput, facts: &mut BrainFacts) {
        self.reconcile(key.modifiers, Some(key.code));
        match key.kind {
            KeyEventKind::Down => self.press(key.code, facts),
            KeyEventKind::FlagsChanged { is_down } => {
                if key.code == KeyCode::CAPS_LOCK {
                    self.press(key.code, facts);
                    self.release(key.code);
                } else if is_down {
                    self.press(key.code, facts);
                } else {
                    self.release(key.code);
                }
            }
            KeyEventKind::Up => self.release(key.code),
        }
    }

    fn press(&mut self, code: KeyCode, facts: &mut BrainFacts) {
        if facts.config.mirroring_paused {
            return;
        }
        let Some(a) = self.planner.key_down(code) else {
            return;
        };
        self.pressed_by.insert(a.code, a.paw);
        facts.last_gaze_target = Some(a.target);
        self.enqueue(PawCommand::Press {
            paw: a.paw,
            target: a.target,
            hold: a.hold,
            is_return: a.is_return,
            code: a.code,
        });
    }

    fn enqueue(&mut self, c: PawCommand) {
        self.pending_commands.push(c);
        if self.pending_commands.len() > Self::MAX_PENDING_COMMANDS {
            let excess = self.pending_commands.len() - Self::MAX_PENDING_COMMANDS;
            self.pending_commands.drain(..excess);
        }
    }

    fn reconcile(&mut self, modifiers: ModifierSet, except: Option<KeyCode>) {
        let held = self.planner.held();
        for paw in Paw::ALL {
            let Some(code) = held[paw] else { continue };
            if Some(code) == except {
                continue;
            }
            let Some(cap) = self.planner.geometry().cap(code) else {
                continue;
            };
            let KeyRole::Modifier(kind, _) = cap.role else {
                continue;
            };
            let flag = match kind {
                ModifierKind::Shift => Some(ModifierSet::SHIFT),
                ModifierKind::Control => Some(ModifierSet::CONTROL),
                ModifierKind::Option => Some(ModifierSet::OPTION),
                ModifierKind::Command => Some(ModifierSet::COMMAND),
                ModifierKind::Function => Some(ModifierSet::FUNCTION),
                ModifierKind::CapsLock => None,
            };
            if let Some(flag) = flag
                && !modifiers.contains(flag)
            {
                self.planner.key_up(code);
                self.pressed_by.remove(&code);
                self.enqueue(PawCommand::Release { paw, code });
            }
        }
    }

    fn release(&mut self, code: KeyCode) {
        let canonical = self
            .planner
            .geometry()
            .cap(code)
            .map(|c| c.code)
            .unwrap_or(code);
        let held_paw = self.planner.key_up(code);
        let Some(paw) = held_paw.or_else(|| self.pressed_by.get(&canonical).copied()) else {
            return;
        };
        self.pressed_by.remove(&canonical);
        self.enqueue(PawCommand::Release {
            paw,
            code: canonical,
        });
    }
}
