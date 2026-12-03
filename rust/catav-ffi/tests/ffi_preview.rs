//! Previews and portraits through the C ABI, called as the Mac shell calls them: a preview made
//! from its module and preview id, started (the skip), stepped on the shell's clock, its options
//! changed, freed; and a portrait's cat advanced at once (`catav_advance`). The handle's own
//! `session()`, `renderer()` and `player()` (Rust only, not exported) check what the calls did.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::behavior_preview::BehaviorPreview;
use catav_core::behavior::module::ModuleID;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
use catav_core::math::min;
use catav_core::modules::new_year::new_year_module::NewYearModule;
use catav_draw::layer_ops::{OpTree, decode};
use catav_ffi::*;
use std::ffi::{CStr, CString, c_char};
use std::ptr;

const INK: &str = r#"{"fur":"ink","eyes":"gold","accessory":"none","keyboard":"spaceGray","increaseContrast":false}"#;

/// A Large cat on an ANSI keyboard, with `settings` (the person's options).
fn setup_with(settings: &str) -> String {
    format!(
        r#"{{"layout":"ansi","theme":{INK},"config":{{"settings":{settings},"mirroringPaused":false}},"widthPt":240}}"#
    )
}

fn setup() -> String {
    setup_with("{}")
}

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}

/// A handle, freed on drop: a preview or a live cat.
struct Handle(*mut CatavCat);

impl Handle {
    fn preview(module: &str, preview: &str) -> Option<Handle> {
        Handle::preview_with(module, preview, &setup())
    }

    fn preview_with(module: &str, preview: &str, setup: &str) -> Option<Handle> {
        let p = unsafe {
            catav_preview_new(c(module).as_ptr(), c(preview).as_ptr(), c(setup).as_ptr())
        };
        (!p.is_null()).then_some(Handle(p))
    }

    fn live(seed: u64, width: f64) -> Handle {
        let setup = setup().replace("240", &width.to_string());
        let p = unsafe { catav_cat_new(c(&setup).as_ptr(), seed) };
        assert!(!p.is_null());
        Handle(p)
    }

    fn start(&self) {
        unsafe { catav_preview_start(self.0) }
    }

    fn step(&self, now: f64) -> CatavFrameInfo {
        unsafe { catav_step(self.0, now, 0, 0.0, 0.0) }
    }

    /// This frame's ops, copied out of the handle.
    fn ops(&self) -> Vec<u8> {
        let bytes = unsafe { catav_layer_ops(self.0) };
        if bytes.len == 0 {
            return vec![];
        }
        unsafe { std::slice::from_raw_parts(bytes.ptr, bytes.len) }.to_vec()
    }

    fn is_done(&self) -> bool {
        unsafe { catav_preview_is_done(self.0) }
    }

    fn set_options(&self, json: &str) -> bool {
        unsafe { catav_preview_set_options(self.0, c(json).as_ptr()) }
    }

    fn mode(&self) -> String {
        let p = unsafe { catav_cat_mode(self.0) };
        assert!(!p.is_null());
        let s = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_string();
        unsafe { catav_string_free(p) };
        s
    }

    fn now(&self) -> f64 {
        self.inner().session().now()
    }

    fn inner(&self) -> &CatavCat {
        unsafe { &*self.0 }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { catav_cat_free(self.0) }
    }
}

/// Every module's previews, in the catalog's order, by module id.
fn catalog_previews() -> Vec<(ModuleID, BehaviorPreview)> {
    BehaviorCatalog::standard()
        .modules()
        .iter()
        .flat_map(|m| m.previews().into_iter().map(move |p| (m.id(), p)))
        .collect()
}

fn preview_of(module: ModuleID, id: &str) -> BehaviorPreview {
    catalog_previews()
        .into_iter()
        .find(|(m, p)| *m == module && p.id == id)
        .map(|(_, p)| p)
        .expect("a catalog preview")
}

// MARK: - Previews

/// Each module's previews, made by id, start (the skip) and play 2 s at 30 fps on the shell's
/// clock: every frame's ops decode and bring a tree to the renderer's drawing, and the scene's
/// time is its skip plus the 2 s.
#[test]
fn every_catalog_preview_plays() {
    let previews = catalog_previews();
    assert!(previews.len() >= 40, "{} previews", previews.len());
    for (module, preview) in previews {
        let name = format!("{module}/{}", preview.id);
        let p = Handle::preview(module.name(), preview.id).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(p.now(), 0.0, "{name}: the scene starts at 0");
        p.start();
        assert!((p.now() - preview.skip).abs() < 1e-9, "{name}: {}", p.now());
        let mut tree = OpTree::new();
        for i in 0..=60 {
            let info = p.step(f64::from(i) / 30.0);
            assert_eq!(info.now, p.now(), "{name}");
            let bytes = p.ops();
            if i == 0 {
                assert!(
                    !bytes.is_empty(),
                    "{name}: the first frame creates the tree"
                );
            }
            tree.apply(&decode(&bytes).unwrap()).unwrap();
            tree.matches(p.inner().renderer().display_list())
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
        assert!(
            (p.now() - (preview.skip + 2.0)).abs() < 1e-9,
            "{name}: {}",
            p.now()
        );
        assert!(!p.mode().is_empty());
    }
}

/// Every preview's cat makes the same choices (`PreviewPlayer::SEED`): two players of a scene
/// send the same op streams, frame for frame.
#[test]
fn a_fixed_seed_plays_the_same() {
    for (module, preview) in catalog_previews() {
        let name = format!("{module}/{}", preview.id);
        let a = Handle::preview(module.name(), preview.id).unwrap();
        let b = Handle::preview(module.name(), preview.id).unwrap();
        a.start();
        b.start();
        for i in 0..=45 {
            let now = f64::from(i) / 30.0;
            assert_eq!(a.step(now), b.step(now), "{name} at {now}");
            assert!(a.ops() == b.ops(), "{name}: the streams differ at {now}");
        }
    }
}

/// The scene runs on its own clock, driven by the shell's: the skip's last step is drawn, then
/// each step moves the scene on by the shell's time since the last step, at most 0.1 s (a stage
/// hidden for a minute comes back one short step on), never back. Its scripted steps fire at
/// scene times: the wake scene's key at 34 s wakes the cat, and the scene is done.
#[test]
fn a_preview_runs_on_the_shells_clock() {
    let wake = preview_of(ModuleID::SLEEP, "wake");
    let p = Handle::preview("sleep", "wake").unwrap();
    p.start();
    let skip = wake.skip;
    assert_eq!(p.now(), skip);
    assert!(!p.is_done());
    // Before any frame the stage shows the cat at the skip's end (asleep), not as it was made.
    let unstarted = Handle::preview("sleep", "wake").unwrap();
    let drawn = p.ops();
    assert!(!drawn.is_empty());
    assert!(
        drawn != unstarted.ops(),
        "the skip's last step wasn't drawn"
    );
    for (now, scene) in [
        (0.0, skip),
        (0.05, skip + 0.05),
        (60.0, skip + 0.15),
        (30.0, skip + 0.15),
        (30.05, skip + 0.2),
    ] {
        let info = p.step(now);
        assert!((info.now - scene).abs() < 1e-9, "at {now}: {}", info.now);
        p.ops();
    }
    let mut now = 30.05;
    let mut tree = OpTree::new();
    unsafe { catav_layer_resync(p.0) };
    while p.now() < skip + wake.length {
        now += 1.0 / 30.0;
        p.step(now);
        tree.apply(&decode(&p.ops()).unwrap()).unwrap();
    }
    tree.matches(p.inner().renderer().display_list()).unwrap();
    assert!(
        p.is_done(),
        "reached {} of {}",
        p.inner().player().unwrap().reached(),
        wake.shows.len()
    );
}

/// The person's options reach the scene's cat at once, inside the sandbox: only the previewed
/// feature is on, whatever the options switch on, and the scene carries on.
#[test]
fn options_change_without_restart() {
    let p =
        Handle::preview_with("newYear", "garland", &setup_with(r#"{"christmas":true}"#)).unwrap();
    p.start();
    for i in 0..=90 {
        p.step(f64::from(i) / 30.0);
    }
    let config = || p.inner().session().cat().brain.config().modules.clone();
    assert!(config().is_on_id(ModuleID::NEW_YEAR, false));
    assert!(
        !config().is_on_id(ModuleID::CHRISTMAS, true),
        "the sandbox's"
    );
    let scene = p.now();
    assert!(p.set_options(r#"{"newYear.colors":1,"christmas":true}"#));
    assert_eq!(config().get(NewYearModule::COLORS), 1.0);
    assert!(!config().is_on_id(ModuleID::CHRISTMAS, true));
    assert_eq!(p.now(), scene, "the scene carries on");
    p.step(3.1);
    assert!(p.now() > scene);
}

/// A preview handle takes every live call: the drawing and the switches as a live cat's, the
/// live inputs (keys, stimuli, the pointer, bedtime, the grab) ignored (its cat senses only its
/// scene's steps), a config refused (its config is the sandbox's), and `catav_advance` steps the
/// scene.
#[test]
fn a_preview_takes_every_live_call() {
    let p = Handle::preview("sleep", "fallAsleep").unwrap();
    p.start();
    p.step(0.0);
    p.ops();
    let session = || p.inner().session();
    let at = p.now();
    let event = CatavKeyEvent {
        kind: 0,
        flags_down: false,
        code: KeyCode::J.0,
        is_repeat: false,
        modifiers: 0,
    };
    unsafe {
        catav_handle_key(p.0, event, c("j").as_ptr(), 0.01);
        assert!(!catav_receive(
            p.0,
            c(r#"{"type":"napRequested"}"#).as_ptr(),
            0.01
        ));
        catav_set_bedtime(p.0, true);
        catav_set_grabbable(p.0, true);
        assert!(!catav_set_config(
            p.0,
            c(r#"{"settings":{"christmas":true},"mirroringPaused":true}"#).as_ptr()
        ));
    }
    assert_eq!(session().cat().brain.facts().last_key_at, -f64::INFINITY);
    assert_eq!(p.now(), at, "no input moved the scene's clock");
    assert!(!session().cat().brain.config().mirroring_paused);
    assert!(!session().cat().anticipating_grab());
    // The pointer isn't sent: a step with one is a step without.
    let q = Handle::preview("sleep", "fallAsleep").unwrap();
    q.start();
    q.step(0.0);
    q.ops();
    for i in 1..=30 {
        let now = f64::from(i) / 30.0;
        unsafe { catav_step(p.0, now, 2, 100.0, 60.0) };
        q.step(now);
        assert!(p.ops() == q.ops(), "the pointer reached the scene at {now}");
    }

    // The look, the keyboard and the switches apply.
    unsafe {
        assert!(catav_set_theme(
            p.0,
            c(&INK.replace("gold", "blue")).as_ptr()
        ));
        assert!(catav_set_labels(p.0, c(r#"{"38":"Й"}"#).as_ptr()));
        catav_set_physical_layout(p.0, 1);
        catav_set_width(p.0, 180.0);
        catav_set_reduce_motion(p.0, true);
        catav_set_show_popups(p.0, false);
    }
    assert_eq!(session().cat().geometry().layout, PhysicalLayout::Iso);
    assert_eq!(p.inner().renderer().geometry().layout, PhysicalLayout::Iso);
    assert!(session().cat().reduce_motion());
    assert!(!session().show_popups);
    assert_eq!(p.inner().renderer().cat().display_scale(), 0.9);
    p.step(1.1);
    let mut tree = OpTree::new();
    unsafe { catav_layer_resync(p.0) };
    tree.apply(&decode(&p.ops()).unwrap()).unwrap();
    tree.matches(p.inner().renderer().display_list()).unwrap();

    // Pausing drops the pop-ups; a paused scene still steps when asked.
    unsafe { catav_set_paused(p.0, true) };
    assert!(session().popups().is_empty());
    p.step(1.2);
    unsafe { catav_set_paused(p.0, false) };

    // `catav_advance` steps the scene on, each step drawn; the shell's clock stays.
    let before = p.now();
    unsafe { catav_advance(p.0, 0.5, 30.0) };
    assert!((p.now() - (before + 0.5)).abs() < 1e-9);
    let info = p.step(1.25);
    assert!((info.now - (before + 0.55)).abs() < 1e-9, "{}", info.now);
    assert!(!p.mode().is_empty());
}

/// Review Focus 3: unknown module and preview ids give NULL, as do a refused setup and text
/// that isn't UTF-8; the preview calls on a NULL or live handle change nothing; bad options are
/// refused and change nothing; a non-finite time steps nothing.
#[test]
fn bad_input_is_refused() {
    let fresh = |module: *const c_char, preview: *const c_char, setup: *const c_char| unsafe {
        catav_preview_new(module, preview, setup)
    };
    let s = c(&setup());
    for (module, preview) in [
        ("sleep", "nope"),
        ("nope", "wake"),
        ("", ""),
        ("sleep", ""),
        ("", "wake"),
        ("Sleep", "wake"),
        ("sleep", "Wake"),
        ("sleep", "wake "),
        // Another module's scene.
        ("sleep", "garland"),
        ("newYear", "wake"),
        // The core cat has no previews.
        ("core", "wake"),
    ] {
        assert!(
            Handle::preview(module, preview).is_none(),
            "made {module}/{preview}"
        );
    }
    let (sleep, wake) = (c("sleep"), c("wake"));
    assert!(fresh(ptr::null(), wake.as_ptr(), s.as_ptr()).is_null());
    assert!(fresh(sleep.as_ptr(), ptr::null(), s.as_ptr()).is_null());
    assert!(fresh(sleep.as_ptr(), wake.as_ptr(), ptr::null()).is_null());
    let not_utf8 = CString::new(vec![b's', 0xFF, 0xFE]).unwrap();
    assert!(fresh(not_utf8.as_ptr(), wake.as_ptr(), s.as_ptr()).is_null());
    assert!(fresh(sleep.as_ptr(), not_utf8.as_ptr(), s.as_ptr()).is_null());
    assert!(fresh(sleep.as_ptr(), wake.as_ptr(), not_utf8.as_ptr()).is_null());
    for setup in [
        String::new(),
        "{".into(),
        "null".into(),
        setup().replace("ansi", "dvorak"),
        setup().replace("240", "0"),
        setup().replace("240", "1e999"),
        setup_with(r#"{"bogus.key":true}"#),
        setup_with(r#"{"sleep.fallAsleepAfter":2e9}"#),
        setup_with(r#"{"core":false}"#),
    ] {
        assert!(
            Handle::preview_with("sleep", "wake", &setup).is_none(),
            "accepted {setup}"
        );
    }
    assert!(Handle::preview("sleep", "wake").is_some());

    // NULL handles.
    let null: *mut CatavCat = ptr::null_mut();
    unsafe {
        catav_preview_start(null);
        assert!(!catav_preview_set_options(null, c("{}").as_ptr()));
        assert!(!catav_preview_is_done(null));
    }

    // A live cat isn't a preview: nothing to start, no options to set, never done.
    let live = Handle::live(7, 240.0);
    live.step(0.5);
    live.start();
    assert_eq!(live.now(), 0.5);
    assert!(!live.set_options("{}"));
    assert!(!live.is_done());
    assert!(live.inner().player().is_none());

    // Bad options change nothing.
    let p = Handle::preview("newYear", "garland").unwrap();
    p.start();
    let config = || p.inner().session().cat().brain.config().modules.entries();
    let before = config();
    for json in [
        "",
        "{",
        "[]",
        "null",
        r#"{"nope":true}"#,
        r#"{"newYear.colors":true}"#,
        r#"{"newYear.colors":1e10}"#,
        r#"{"newYear":1}"#,
        r#"{"core":false}"#,
    ] {
        assert!(!p.set_options(json), "accepted {json}");
        assert_eq!(config(), before, "{json}");
    }
    unsafe {
        assert!(!catav_preview_set_options(p.0, ptr::null()));
        assert!(!catav_preview_set_options(p.0, not_utf8.as_ptr()));
    }
    assert_eq!(config(), before);

    // A non-finite time steps nothing and returns the last info.
    let last = p.step(0.5);
    p.ops();
    for now in [f64::NAN, f64::INFINITY, -f64::INFINITY] {
        assert_eq!(unsafe { catav_step(p.0, now, 0, 0.0, 0.0) }, last);
        assert!(p.ops().is_empty(), "stepped at {now}");
        unsafe { catav_advance(p.0, now, 30.0) };
    }
    assert_eq!(p.now(), last.now);
    // Huge finite times are one clamped step each.
    for now in [f64::MAX, -f64::MAX, 1e300] {
        let before = p.now();
        let info = p.step(now);
        assert!(info.now >= before && info.now <= before + 0.1 + 1e-9);
        decode(&p.ops()).unwrap();
    }
}

// MARK: - Portraits

/// A portrait's cat: 0.6 s at 30 fps at once (18 steps, each drawn), its time moved by 0.6, and
/// the ops after it bring an empty tree to the renderer's drawing.
#[test]
fn advance_steps_and_draws() {
    let cat = Handle::live(42, 200.0);
    unsafe { catav_advance(cat.0, 0.6, 30.0) };
    assert!((cat.now() - 0.6).abs() < 1e-9, "{}", cat.now());
    let bytes = cat.ops();
    assert!(!bytes.is_empty());
    let mut tree = OpTree::new();
    tree.apply(&decode(&bytes).unwrap()).unwrap();
    tree.matches(cat.inner().renderer().display_list()).unwrap();
    assert_eq!(cat.mode(), "idle");

    // As its 18 frames stepped one by one, at the times it steps to.
    let by_steps = Handle::live(42, 200.0);
    let (mut t, mut remaining, mut frames) = (0.0, 0.6, 0);
    while remaining > 1e-9 {
        let d = min(1.0 / 30.0, remaining);
        t += d;
        by_steps.step(t);
        remaining -= d;
        frames += 1;
    }
    assert_eq!(frames, 18);
    assert!(
        (by_steps.now() - cat.now()).abs() < 1e-9,
        "{}",
        by_steps.now()
    );
    assert!(by_steps.ops() == bytes, "an advance draws as its frames do");
}

/// `catav_advance` takes at most 10 000 steps: exactly 10 000 run, 10 001 are refused whole.
#[test]
fn advance_refuses_more_than_10000_steps() {
    let cat = Handle::live(42, 200.0);
    unsafe { catav_advance(cat.0, 10_001.0, 1.0) };
    assert_eq!(cat.now(), 0.0);
    unsafe { catav_advance(cat.0, 1.0, 10_001.0) };
    assert_eq!(cat.now(), 0.0);
    unsafe { catav_advance(cat.0, 10_000.0, 1.0) };
    assert_eq!(cat.now(), 10_000.0);
    decode(&cat.ops()).unwrap();
}
