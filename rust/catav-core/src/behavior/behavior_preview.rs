//! `Behavior/BehaviorPreview.swift`.

use super::activity::Activity;
use super::cat_brain::{BrainConfig, BrainOutput};
use super::gesture::Gesture;
use super::modes::mode::Mode;
use super::props::PropID;
use super::senses::stimulus::{ActivityRequested, Stimulus};
use crate::geom::Point;
use crate::input::key_event::{KeyEvent, KeyEventKind};
use crate::keyboard::demo_keys::DemoKeys;
use crate::keyboard::key_code::KeyCode;
use std::fmt;
use std::ops::RangeInclusive;
use std::sync::Arc;

/// A scene a module plays in Settings so the person can see a behavior without waiting for its
/// moment: a setup on top of their options, scripted steps, a skip over the wait, and what the
/// scene must show (held by the catalog-wide contract test).
///
/// Times are scene seconds: the scene starts at 0, the stage shows it from `skip` to
/// `skip + length`, and then the cat carries on as itself.
#[derive(Clone)]
pub struct BehaviorPreview {
    /// Unique within its module.
    pub id: &'static str,
    pub title: &'static str,
    /// When it happens in real life, one line.
    pub when: &'static str,
    /// Changes to the sandbox config, applied on top of the person's options.
    pub setup: Arc<dyn Fn(&mut BrainConfig) + Send + Sync>,
    /// Scene seconds run fast and unshown before the stage shows the scene (at most 15 minutes).
    pub skip: f64,
    pub steps: Vec<PreviewStep>,
    /// Seconds shown after the skip.
    pub length: f64,
    /// What the scene reaches, in order, within `skip + length`.
    pub shows: Vec<PreviewTarget>,
}

impl BehaviorPreview {
    /// The longest skip a preview may ask for.
    pub const MAX_SKIP: f64 = 15.0 * 60.0;

    /// Swift's initializer with no setup, `skip: 0` and no steps (see the `with_…` builders).
    pub fn new(
        id: &'static str,
        title: &'static str,
        when: &'static str,
        length: f64,
        shows: Vec<PreviewTarget>,
    ) -> BehaviorPreview {
        BehaviorPreview {
            id,
            title,
            when,
            setup: Arc::new(|_| {}),
            skip: 0.0,
            steps: vec![],
            length,
            shows,
        }
    }

    pub fn with_setup(
        mut self,
        setup: impl Fn(&mut BrainConfig) + Send + Sync + 'static,
    ) -> BehaviorPreview {
        self.setup = Arc::new(setup);
        self
    }

    pub fn with_skip(mut self, skip: f64) -> BehaviorPreview {
        self.skip = skip;
        self
    }

    pub fn with_steps(mut self, steps: Vec<PreviewStep>) -> BehaviorPreview {
        self.steps = steps;
        self
    }
}

/// What happens in one step (Swift's `PreviewStep.Event`).
#[derive(Clone, Debug)]
pub enum PreviewStepEvent {
    Stimulus(Arc<dyn Stimulus>),
    /// Goes through the view's keyboard entry point (key pop-ups included).
    Key(KeyEvent),
    /// A pointer position in canvas units, or `None` when it leaves the cat.
    Pointer(Option<Point>),
}

/// One scripted thing that happens to the preview cat, at a scene time.
#[derive(Clone, Debug)]
pub struct PreviewStep {
    pub at: f64,
    pub event: PreviewStepEvent,
}

impl PreviewStep {
    pub fn new(at: f64, event: PreviewStepEvent) -> PreviewStep {
        PreviewStep { at, event }
    }

    pub fn send(stimulus: impl Stimulus, t: f64) -> PreviewStep {
        PreviewStep::new(t, PreviewStepEvent::Stimulus(Arc::new(stimulus)))
    }

    /// Plays `activity` now.
    pub fn play(activity: Activity, t: f64) -> PreviewStep {
        PreviewStep::send(ActivityRequested { activity }, t)
    }

    /// A press: down at `t`, up 0.07 s later.
    pub fn key(code: KeyCode, characters: &str, t: f64) -> Vec<PreviewStep> {
        let event = |kind, time| {
            let mut e = KeyEvent::new(kind, code, time);
            e.characters = characters.to_string();
            PreviewStepEvent::Key(e)
        };
        vec![
            PreviewStep::new(t, event(KeyEventKind::Down, t)),
            PreviewStep::new(t + 0.07, event(KeyEventKind::Up, t + 0.07)),
        ]
    }

    /// Types `text` (US keys), one character every `every` seconds from `from`; characters with no
    /// key are skipped (their time still passes). Swift's `type(_:from:every:)`.
    pub fn type_text(text: &str, from: f64, every: f64) -> Vec<PreviewStep> {
        let mut out: Vec<PreviewStep> = vec![];
        let mut t = from;
        for ch in text.chars() {
            if let Some(code) = DemoKeys::code(ch) {
                out.extend(PreviewStep::key(code, &ch.to_string(), t));
            }
            t += every;
        }
        out
    }

    /// Strokes the head: the pointer goes back and forth over it from `from`, then leaves at `to`.
    pub fn strokes(from: f64, to: f64) -> Vec<PreviewStep> {
        let mut out: Vec<PreviewStep> = vec![];
        let mut t = from;
        let mut i: i64 = 0;
        while t < to {
            let x = if i % 2 == 0 { 86.0 } else { 114.0 };
            out.push(PreviewStep::new(
                t,
                PreviewStepEvent::Pointer(Some(Point::new(x, 52.0))),
            ));
            t += 0.14;
            i += 1;
        }
        out.push(PreviewStep::new(to, PreviewStepEvent::Pointer(None)));
        out
    }
}

/// Something a preview must show: met by one frame's brain output.
#[derive(Clone)]
pub struct PreviewTarget {
    pub description: String,
    pub is_met: Arc<dyn Fn(&BrainOutput) -> bool + Send + Sync>,
}

impl PreviewTarget {
    pub fn new(
        description: impl Into<String>,
        is_met: impl Fn(&BrainOutput) -> bool + Send + Sync + 'static,
    ) -> PreviewTarget {
        PreviewTarget {
            description: description.into(),
            is_met: Arc::new(is_met),
        }
    }

    pub fn mode(mode: Mode) -> PreviewTarget {
        PreviewTarget::new(format!("mode {mode}"), move |o| o.mode == mode)
    }

    /// The activity starts.
    pub fn activity(activity: Activity) -> PreviewTarget {
        PreviewTarget::new(format!("activity {}", activity.name), move |o| {
            o.started_activity.as_ref() == Some(&activity)
        })
    }

    pub fn gesture(gesture: Gesture) -> PreviewTarget {
        PreviewTarget::new(format!("gesture {}", gesture.name), move |o| {
            o.gestures.contains(&gesture)
        })
    }

    /// The prop is out; with `fill`, only while its fill is in that range (some props use their
    /// fill for other values, so none is required by default).
    pub fn prop(id: PropID, fill: Option<RangeInclusive<f64>>) -> PreviewTarget {
        let description = match &fill {
            Some(r) => format!("prop {id} fill {:?}...{:?}", r.start(), r.end()),
            None => format!("prop {id}"),
        };
        PreviewTarget::new(description, move |o| {
            o.props
                .iter()
                .any(|p| p.id == id && fill.as_ref().map(|r| r.contains(&p.fill)).unwrap_or(true))
        })
    }

    pub fn in_zone() -> PreviewTarget {
        PreviewTarget::new("in the zone", |o| o.in_zone)
    }
}

impl fmt::Display for PreviewTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.description)
    }
}
