//! Demo typing (`MacShell/View/CatView.swift` `runDemo`): the cat types a given text on a loop,
//! for the Settings preview and the first-run window.
//!
//! The text's first pass starts 0.8 s after it is set. Each character with a demo key
//! (`DemoKeys`, the US key that types it) is a key down and, 0.07 s later, its key up; the next
//! character comes 0.13–0.24 s after the last (drawn per key), and 0.2 s more for a character
//! without a demo key. The next pass starts 2.2 s after the last one ends. Each key is pressed
//! at the first step that reaches it, stamped at that step's time, and goes to the cat with an
//! `ActivityReport(0, 0)` ([`DemoTyper::press_due`]). The text is walked by `Character`, as
//! Swift does: one of more than one scalar has no demo key.

use crate::driver::CatDriver;
use crate::labels::graphemes;
use catav_core::behavior::senses::stimulus::ActivityReport;
use catav_core::input::key_event::{KeyEvent, KeyEventKind};
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::random::Random;
use std::collections::VecDeque;
use std::ops::RangeInclusive;

/// From setting the text to its first key.
pub const FIRST_PASS_DELAY: f64 = 0.8;
/// From a key's down to its up.
pub const KEY_UP_AFTER: f64 = 0.07;
/// From one key's down to the next, drawn per key (about 5.4 keys/s).
pub const KEY_INTERVAL: RangeInclusive<f64> = 0.13..=0.24;
/// Added for a character without a demo key.
pub const UNMAPPED_GAP: f64 = 0.2;
/// From a pass's end to the next pass.
pub const LOOP_PAUSE: f64 = 2.2;

/// A demo text's keys, queued pass by pass.
pub struct DemoTyper {
    text: Option<String>,
    /// The pass's keys still to press, in time order, each with its time.
    queue: VecDeque<(f64, KeyEvent)>,
    next_pass: f64,
    interval: RangeInclusive<f64>,
    random: Random,
}

impl DemoTyper {
    /// No text yet; `seed` draws the intervals (any seed: demo typing isn't part of the traces).
    pub fn new(seed: u64) -> DemoTyper {
        DemoTyper {
            text: None,
            queue: VecDeque::new(),
            next_pass: 0.0,
            interval: KEY_INTERVAL,
            random: Random::new(seed),
        }
    }

    /// The text to type on a loop, or none, at `now`: the queue goes, and the text's first pass
    /// starts [`FIRST_PASS_DELAY`] later.
    pub fn set_text(&mut self, text: Option<&str>, now: f64) {
        self.text = text.map(str::to_string);
        self.queue.clear();
        self.next_pass = now + FIRST_PASS_DELAY;
    }

    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// The time from one key's down to the next (only the energy probe changes it: a steady
    /// 1/8 s).
    pub fn set_key_interval(&mut self, interval: RangeInclusive<f64>) {
        self.interval = interval;
    }

    /// The pass's keys still to press, in time order, each with its time.
    pub fn queue(&self) -> &VecDeque<(f64, KeyEvent)> {
        &self.queue
    }

    /// The keys due by `t`, each stamped `t`, queueing the next pass first when the last one is
    /// done and its pause is over.
    pub fn due(&mut self, t: f64) -> Vec<KeyEvent> {
        let Some(text) = self.text.as_deref().filter(|s| !s.is_empty()) else {
            return vec![];
        };
        if self.queue.is_empty() && t >= self.next_pass {
            let mut at = t;
            let mut pass = vec![];
            for ch in graphemes(text) {
                let mut scalars = ch.chars();
                let code = match (scalars.next(), scalars.next()) {
                    (Some(c), None) => DemoKeys::code(c),
                    _ => None,
                };
                let Some(code) = code else {
                    at += UNMAPPED_GAP;
                    continue;
                };
                let key = |kind, time| KeyEvent {
                    characters: ch.to_string(),
                    is_repeat: false,
                    ..KeyEvent::new(kind, code, time)
                };
                pass.push((at, key(KeyEventKind::Down, at)));
                pass.push((at + KEY_UP_AFTER, key(KeyEventKind::Up, at + KEY_UP_AFTER)));
                at += self.random.in_closed(self.interval.clone());
            }
            pass.sort_by(|a, b| a.0.total_cmp(&b.0));
            self.queue = pass.into();
            self.next_pass = at + LOOP_PAUSE;
        }
        let mut out = vec![];
        while self.queue.front().is_some_and(|(at, _)| *at <= t) {
            if let Some((_, e)) = self.queue.pop_front() {
                out.push(KeyEvent { time: t, ..e });
            }
        }
        out
    }

    /// Presses the keys due by `t` on `driver`, each at `t` with an `ActivityReport(0, 0)`
    /// (what each demo key tells the brain: activity just now), and returns how many it
    /// pressed (downs and ups). Call before the step at `t`; a shell with a
    /// [`FramePacer`](crate::pacer::FramePacer) tells it of the keys
    /// ([`FramePacer::on_key`](crate::pacer::FramePacer::on_key)) when this is not 0, as
    /// `CatView` does.
    pub fn press_due(&mut self, t: f64, driver: &mut CatDriver) -> usize {
        let keys = self.due(t);
        let pressed = keys.len();
        for key in keys {
            driver.handle_key(key, t);
            driver.receive(
                &ActivityReport {
                    since_any_input: 0.0,
                    since_keyboard: 0.0,
                },
                t,
            );
        }
        pressed
    }
}
