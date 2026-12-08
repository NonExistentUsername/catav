use super::events::{GoldenEvent, GoldenRunner, GoldenScenarios, Timed};
use catav_core::animation::pose::Pose;
use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, BrainOutput};
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::senses::stimulus::Stimulus;
use catav_core::cat::Cat;
use catav_core::geom::Point;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use std::sync::Arc;

/// One tick of a `TestCat`.
#[derive(Clone, Debug)]
pub struct Frame {
    pub t: f64,
    pub output: BrainOutput,
    pub pose: Pose,
}

/// The cat in tests, in the domain's own words: say what happens and when, then run the clock.
/// Built on the golden-master runner, so it drives the brain and animator the way the app does.
pub struct TestCat {
    cat: Cat,
    last_pose: Pose,
    fps: f64,
    queue: Vec<Timed>,
    k: i64,
    frames: Vec<Frame>,
}

impl TestCat {
    /// `TestCat()`: the standard catalog, the default config, 30 fps, no tracing.
    pub fn new() -> TestCat {
        TestCat::with(BehaviorCatalog::standard(), BrainConfig::new(), 30.0, false)
    }

    /// A cat on `catalog` and `config`, stepped at `fps`, with or without a trace.
    pub fn with(
        catalog: Arc<BehaviorCatalog>,
        config: BrainConfig,
        fps: f64,
        tracing: bool,
    ) -> TestCat {
        let mut cat = Cat::new(
            KeyboardGeometry::make(PhysicalLayout::Ansi),
            config,
            42,
            0.0,
            catalog,
        );
        cat.set_tracing(tracing);
        TestCat {
            cat,
            last_pose: Pose::sitting(),
            fps,
            queue: vec![],
            k: 0,
            frames: vec![],
        }
    }

    // MARK: What happens

    pub fn press(&mut self, code: KeyCode, t: f64) {
        self.schedule(GoldenScenarios::tap(code, "", t));
    }

    pub fn r#type(&mut self, text: &str, from: f64, every: f64) {
        self.schedule(GoldenScenarios::r#type(text, from, every));
    }

    pub fn stroke(&mut self, from: f64, to: f64) {
        self.schedule(GoldenScenarios::strokes(from, to));
    }

    pub fn pointer(&mut self, p: Point, t: f64) {
        self.schedule(vec![(
            t,
            GoldenEvent::Pointer {
                point: Some(p),
                over_cat: false,
            },
        )]);
    }

    pub fn send(&mut self, stimulus: impl Stimulus, t: f64) {
        self.schedule(vec![(t, GoldenEvent::Stimulus(Arc::new(stimulus)))]);
    }

    pub fn nap(&mut self, t: f64) {
        self.schedule(vec![(t, GoldenEvent::Nap)]);
    }

    pub fn play(&mut self, activity: &Activity, t: f64) {
        self.schedule(vec![(t, GoldenEvent::Force(activity.clone()))]);
    }

    /// The person changes the settings (a module switch or option).
    pub fn set(&mut self, config: BrainConfig, t: f64) {
        self.schedule(vec![(t, GoldenEvent::Config(config))]);
    }

    /// Ticks the brain and animator at `fps` up to and including `end`, applying what was scheduled.
    pub fn run(&mut self, end: f64) -> Vec<Frame> {
        let mut out: Vec<Frame> = vec![];
        while (self.k as f64) / self.fps <= end + 1e-9 {
            let t = (self.k as f64) / self.fps;
            while let Some(next) = self.queue.first() {
                if next.0 > t + 1e-9 {
                    break;
                }
                let (at, e) = self.queue.remove(0);
                GoldenRunner::apply(&e, at, &mut self.cat);
            }
            let f = self.cat.step(1.0 / self.fps, t);
            self.last_pose = f.pose.clone();
            out.push(Frame {
                t,
                output: f.output,
                pose: f.pose,
            });
            self.k += 1;
        }
        self.frames.extend(out.iter().cloned());
        out
    }

    // MARK: What the cat did

    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }

    pub fn mode(&self) -> Mode {
        self.frames
            .last()
            .map(|f| f.output.mode)
            .unwrap_or(Mode::IDLE)
    }

    pub fn pose(&self) -> &Pose {
        &self.last_pose
    }

    pub fn started_activities(&self) -> Vec<Activity> {
        self.frames
            .iter()
            .filter_map(|f| f.output.started_activity.clone())
            .collect()
    }

    pub fn gestures(&self) -> Vec<Gesture> {
        self.frames
            .iter()
            .flat_map(|f| f.output.gestures.iter().cloned())
            .collect()
    }

    /// Ordered by time, then by listed position; a stable sort by `t` gives that order.
    fn schedule(&mut self, events: Vec<Timed>) {
        self.queue.extend(events);
        self.queue
            .sort_by(|a, b| a.0.partial_cmp(&b.0).expect("event times are numbers"));
    }
}

impl Default for TestCat {
    fn default() -> TestCat {
        TestCat::new()
    }
}
