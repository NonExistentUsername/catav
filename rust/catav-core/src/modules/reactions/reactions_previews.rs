//! `Modules/Reactions/ReactionsPreviews.swift`.

use super::reactions_module::ReactionsModule;
use crate::behavior::behavior_preview::{
    BehaviorPreview, PreviewStep, PreviewStepEvent, PreviewTarget,
};
use crate::behavior::gesture::Gesture;
use crate::behavior::props::PropID;
use crate::behavior::senses::stimulus::ModifiersReported;
use crate::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use crate::keyboard::demo_keys::DemoKeys;
use crate::keyboard::key_code::KeyCode;

/// `ReactionsModule`'s previews.
pub(super) fn previews() -> Vec<BehaviorPreview> {
    let pangram = "the quick brown fox jumps over the lazy dog ";
    let deletes: Vec<PreviewStep> = (0..6)
        .flat_map(|i| PreviewStep::key(KeyCode::DELETE, "\u{7f}", 0.5 + 0.22 * (i as f64)))
        .collect();
    let mut enter_tap = PreviewStep::type_text("ok", 0.5, 0.18);
    enter_tap.extend(PreviewStep::key(KeyCode::RETURN, "\r", 1.0));
    let mut copy_paste = chord(KeyCode::C, 0.5);
    copy_paste.extend(chord(KeyCode::V, 3.5));
    let mut caps = vec![PreviewStep::send(
        ModifiersReported {
            modifiers: ModifierSet::CAPS_LOCK,
        },
        0.3,
    )];
    caps.extend(shout("hello", 1.0, 0.25));
    caps.push(PreviewStep::send(
        ModifiersReported {
            modifiers: ModifierSet::EMPTY,
        },
        4.5,
    ));
    vec![
        BehaviorPreview::new(
            "zone",
            "In the zone",
            "When you type fast and steady, its ears go forward.",
            12.0,
            vec![PreviewTarget::in_zone()],
        )
        .with_steps(PreviewStep::type_text(&pangram.repeat(4), 0.5, 0.11)),
        BehaviorPreview::new(
            "deleteSpree",
            "Delete spree",
            "After a run of deletes, its ears go flat.",
            4.0,
            vec![PreviewTarget::gesture(Gesture::ears_flat())],
        )
        .with_steps(deletes),
        BehaviorPreview::new(
            "enterTap",
            "Nod at Return",
            "When you press Return.",
            3.0,
            vec![PreviewTarget::gesture(Gesture::enter_tap())],
        )
        .with_steps(enter_tap),
        BehaviorPreview::new(
            "copyPaste",
            "Copy and paste",
            "When you press ⌘C, then ⌘V.",
            5.0,
            vec![
                PreviewTarget::gesture(Gesture::pick_up_chip()),
                PreviewTarget::prop(PropID::COPY_CHIP, None),
                PreviewTarget::gesture(Gesture::pat_chip()),
            ],
        )
        .with_setup(|c| c.modules.set(ReactionsModule::COPY_PASTE, true))
        .with_steps(copy_paste),
        BehaviorPreview::new(
            "save",
            "Save",
            "When you press ⌘S.",
            2.0,
            vec![PreviewTarget::gesture(Gesture::save_stamp())],
        )
        .with_setup(|c| c.modules.set(ReactionsModule::SAVE, true))
        .with_steps(chord(KeyCode::S, 0.5)),
        BehaviorPreview::new(
            "heldKey",
            "Held key",
            "When you hold a key down.",
            4.0,
            vec![PreviewTarget::gesture(Gesture::lean_on_key())],
        )
        .with_setup(|c| c.modules.set(ReactionsModule::HELD_KEY, true))
        .with_steps(hold(KeyCode::DELETE, 0.5, 3.2)),
        BehaviorPreview::new(
            "capsLock",
            "Caps Lock",
            "When you type with Caps Lock on.",
            5.0,
            vec![
                PreviewTarget::prop(PropID::CAPS_LOCK_LIGHT, None),
                PreviewTarget::gesture(Gesture::caps_shout()),
            ],
        )
        .with_setup(|c| c.modules.set(ReactionsModule::CAPS_LOCK, true))
        .with_steps(caps),
    ]
}

/// A key event with no characters.
fn event(
    kind: KeyEventKind,
    code: KeyCode,
    is_repeat: bool,
    modifiers: ModifierSet,
    t: f64,
) -> PreviewStep {
    let mut e = KeyEvent::new(kind, code, t);
    e.is_repeat = is_repeat;
    e.modifiers = modifiers;
    PreviewStep::new(t, PreviewStepEvent::Key(e))
}

/// ⌘ and a key: down, then up 0.08 s later.
fn chord(code: KeyCode, t: f64) -> Vec<PreviewStep> {
    let command = ModifierSet::COMMAND;
    vec![
        event(KeyEventKind::Down, code, false, command, t),
        event(KeyEventKind::Up, code, false, command, t + 0.08),
    ]
}

/// A key held from `from` (auto-repeating every 0.1 s after half a second) to `to`.
fn hold(code: KeyCode, from: f64, to: f64) -> Vec<PreviewStep> {
    let none = ModifierSet::EMPTY;
    let mut out = vec![event(KeyEventKind::Down, code, false, none, from)];
    let mut t = from + 0.5;
    while t < to {
        out.push(event(KeyEventKind::Down, code, true, none, t));
        t += 0.1;
    }
    out.push(event(KeyEventKind::Up, code, false, none, to));
    out
}

/// Letters typed with Caps Lock on (shown in capitals).
fn shout(text: &str, from: f64, every: f64) -> Vec<PreviewStep> {
    let mut out: Vec<PreviewStep> = vec![];
    let mut t = from;
    for ch in text.chars() {
        let Some(code) = DemoKeys::code(ch) else {
            t += every;
            continue;
        };
        let s = ch.to_uppercase().to_string();
        let key = |kind, time| {
            let mut e = KeyEvent::new(kind, code, time);
            e.characters = s.clone();
            e.modifiers = ModifierSet::CAPS_LOCK;
            PreviewStep::new(time, PreviewStepEvent::Key(e))
        };
        out.push(key(KeyEventKind::Down, t));
        out.push(key(KeyEventKind::Up, t + 0.07));
        t += every;
    }
    out
}
