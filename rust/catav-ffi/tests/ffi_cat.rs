//! The live cat through its C ABI, called as the Mac shell calls it: create, step, read the
//! layer ops, send input and settings, free. The handle's own `session()` and `renderer()` (Rust
//! only, not exported) check what the calls changed.

use catav_core::behavior::modes::strategies::FrameRatePreference;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_draw::layer_ops::{LayerKind, Op, OpTree, decode};
use catav_draw::theme::{Accessory, CatTheme, EyeColor, FurColor, KeyboardFinish};
use catav_ffi::*;
use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::ptr;
use std::time::Instant;

const INK: &str = r#"{"fur":"ink","eyes":"gold","accessory":"none","keyboard":"spaceGray","increaseContrast":false}"#;

/// A Large cat on an ANSI keyboard, every setting at its default.
fn setup(width: f64) -> String {
    format!(
        r#"{{"layout":"ansi","theme":{INK},"config":{{"settings":{{}},"mirroringPaused":false,"sleepDelay":300}},"widthPt":{width}}}"#
    )
}

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}

/// A handle, freed on drop.
struct Cat(*mut CatavCat);

impl Cat {
    fn new() -> Cat {
        Cat::with(&setup(240.0))
    }

    fn with(setup: &str) -> Cat {
        let cat = unsafe { catav_cat_new(c(setup).as_ptr(), 7) };
        assert!(!cat.is_null(), "refused {setup}");
        Cat(cat)
    }

    fn step(&self, now: f64) -> CatavFrameInfo {
        unsafe { catav_step(self.0, now, 0, 0.0, 0.0) }
    }

    fn step_at(&self, now: f64, x: f64, y: f64) -> CatavFrameInfo {
        unsafe { catav_step(self.0, now, 2, x, y) }
    }

    /// This frame's ops, copied out of the handle.
    fn ops(&self) -> Vec<u8> {
        let bytes = unsafe { catav_layer_ops(self.0) };
        if bytes.len == 0 {
            return vec![];
        }
        unsafe { std::slice::from_raw_parts(bytes.ptr, bytes.len) }.to_vec()
    }

    fn key(&self, kind: u8, code: KeyCode, characters: &[u8], now: f64) {
        let event = CatavKeyEvent {
            kind,
            flags_down: false,
            code: code.0,
            is_repeat: false,
            modifiers: 0,
        };
        let chars = CString::new(characters).unwrap();
        unsafe { catav_handle_key(self.0, event, chars.as_ptr(), now) }
    }

    fn receive(&self, json: &str, now: f64) -> bool {
        unsafe { catav_receive(self.0, c(json).as_ptr(), now) }
    }

    fn mode(&self) -> String {
        let p = unsafe { catav_cat_mode(self.0) };
        assert!(!p.is_null());
        let s = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_string();
        unsafe { catav_string_free(p) };
        s
    }

    fn inner(&self) -> &CatavCat {
        unsafe { &*self.0 }
    }
}

impl Drop for Cat {
    fn drop(&mut self) {
        unsafe { catav_cat_free(self.0) }
    }
}

/// What an executor holds, enough to follow the tests' layers: each handle's kind, sublayers,
/// opacity and text.
#[derive(Default)]
struct Layers {
    kinds: HashMap<u32, LayerKind>,
    children: HashMap<u32, Vec<u32>>,
    opacity: HashMap<u32, f32>,
    text: HashMap<u32, String>,
}

impl Layers {
    fn apply(&mut self, bytes: &[u8]) -> Vec<Op> {
        let ops = decode(bytes).expect("a well-formed stream");
        for op in &ops {
            match op {
                Op::Create { handle, kind } => {
                    self.kinds.insert(*handle, *kind);
                    self.opacity.insert(*handle, 1.0);
                }
                Op::Remove { handle } => {
                    self.kinds.remove(handle);
                    self.children.remove(handle);
                    self.opacity.remove(handle);
                    self.text.remove(handle);
                }
                Op::Children { handle, children } => {
                    self.children.insert(*handle, children.clone());
                }
                Op::Opacity { handle, opacity } => {
                    self.opacity.insert(*handle, *opacity);
                }
                Op::Text { handle, text } => {
                    self.text.insert(*handle, text.text.clone());
                }
                _ => {}
            }
        }
        ops
    }

    fn parent(&self, handle: u32) -> Option<u32> {
        self.children
            .iter()
            .find(|(_, kids)| kids.contains(&handle))
            .map(|(p, _)| *p)
    }

    /// The handles of the text layers showing `s`.
    fn showing(&self, s: &str) -> Vec<u32> {
        let mut found: Vec<u32> = self
            .text
            .iter()
            .filter(|(_, t)| t.as_str() == s)
            .map(|(h, _)| *h)
            .collect();
        found.sort();
        found
    }
}

fn texts(ops: &[Op]) -> Vec<String> {
    ops.iter()
        .filter_map(|op| match op {
            Op::Text { text, .. } => Some(text.text.clone()),
            _ => None,
        })
        .collect()
}

// MARK: - Stepping

#[test]
fn a_live_cat_steps_and_emits_ops() {
    let cat = Cat::new();
    let mut tree = OpTree::new();
    let info = cat.step(0.0);
    assert_eq!(info.now, 0.0);
    let first = cat.ops();
    assert_eq!(first.first(), Some(&1), "the format version");
    let ops = decode(&first).unwrap();
    assert_eq!(ops.last(), Some(&Op::EndFrame));
    assert!(ops.iter().any(|op| matches!(op, Op::Create { .. })));
    tree.apply(&ops).unwrap();
    tree.matches(cat.inner().renderer().display_list()).unwrap();
    assert!(cat.ops().is_empty(), "no step, no change");

    for i in 1..=30 {
        let now = f64::from(i) / 30.0;
        let info = cat.step(now);
        assert_eq!(info.now, now);
        let rate = cat.inner().session().frame_rate();
        assert_eq!(
            (info.fps_min, info.fps_max, info.fps_preferred),
            (rate.minimum, rate.maximum, rate.preferred)
        );
        tree.apply(&decode(&cat.ops()).unwrap()).unwrap();
        tree.matches(cat.inner().renderer().display_list()).unwrap();
    }
    assert_eq!(cat.mode(), "idle");
    assert_eq!(
        cat.inner().session().frame_rate(),
        FrameRatePreference::CALM
    );

    // A resync creates the whole tree again, for an emptied executor.
    unsafe { catav_layer_resync(cat.0) };
    let mut fresh = OpTree::new();
    fresh.apply(&decode(&cat.ops()).unwrap()).unwrap();
    fresh
        .matches(cat.inner().renderer().display_list())
        .unwrap();

    // The Mac's layers are Core Animation's: it draws on screen, with text, and runs the Zzz.
    let options = cat.inner().renderer().cat().options();
    assert!(options.on_screen && options.text && options.core_animation);
}

/// An idle frame sends only what changed: the breathing's transforms and the few paths it
/// bends, a small part of the whole tree. A layer that only moves or fades costs at most
/// 40 bytes (one `Transform`, 29, and one `Opacity`, 9: no op is sent twice), and idle frames
/// average under 4 KB (the study measured 2.5 KB); a blink, which swaps the eyes' layers, stays
/// under a quarter of the tree.
#[test]
fn an_idle_step_emits_few_ops() {
    let cat = Cat::new();
    cat.step(0.0);
    let tree = cat.ops().len();
    let (mut total, mut largest) = (0, 0);
    let frames: u32 = 90;
    for i in 1..=frames {
        cat.step(f64::from(i) / 30.0);
        let bytes = cat.ops();
        let mut sent: Vec<(u32, String)> = decode(&bytes)
            .unwrap()
            .iter()
            .filter(|op| **op != Op::EndFrame)
            .map(|op| {
                (
                    op.handle(),
                    format!("{op:?}")
                        .split([' ', '{'])
                        .next()
                        .unwrap()
                        .to_string(),
                )
            })
            .collect();
        let count = sent.len();
        sent.sort();
        sent.dedup();
        assert_eq!(
            sent.len(),
            count,
            "frame {i}: an op sent twice to one layer"
        );
        total += bytes.len();
        largest = largest.max(bytes.len());
    }
    assert_eq!(cat.mode(), "idle");
    let mean = total / frames as usize;
    assert!(mean < 4096, "{mean} bytes a frame");
    assert!(largest * 4 < tree, "{largest} bytes, the tree is {tree}");
}

/// Review Focus 5: after a day away the first step is one clamped step, quick, with a bounded
/// op stream.
#[test]
fn a_day_long_gap_is_one_step() {
    let cat = Cat::new();
    cat.step(0.0);
    cat.ops();
    let start = Instant::now();
    let info = cat.step(86_400.0);
    let bytes = cat.ops();
    let took = start.elapsed();
    assert!(took.as_millis() < 50, "{took:?}");
    assert!(bytes.len() < 64 * 1024, "{} bytes", bytes.len());
    assert_eq!(info.now, 86_400.0);
    assert_eq!(cat.inner().session().now(), 86_400.0);
}

#[test]
fn purring_is_on_the_frame_info() {
    let cat = Cat::new();
    for i in 0..=150 {
        assert!(!cat.step(f64::from(i) / 30.0).purring);
    }
    // Strokes over the head, as `stroke_gives_petting_and_purr` gives the brain.
    let mut purring = false;
    for i in 0..20 {
        let x = if i % 2 == 0 { 100.0 } else { 110.0 };
        purring = cat.step_at(5.2 + f64::from(i) * 0.2, x, 60.0).purring;
        if purring {
            break;
        }
    }
    assert!(purring);
    assert_eq!(cat.mode(), "petting");
}

// MARK: - Input

/// Review Focus 2: once the cat is paused, no layer and no later op keeps the typed text.
#[test]
fn pausing_removes_popup_layers() {
    let cat = Cat::new();
    let mut layers = Layers::default();
    for i in 0..=15 {
        cat.step(f64::from(i) / 30.0);
        layers.apply(&cat.ops());
    }
    cat.key(0, KeyCode::J, b"j", 0.51);
    let mut t = 0.5;
    let mut popped = vec![];
    for _ in 0..60 {
        t += 1.0 / 60.0;
        cat.step(t);
        layers.apply(&cat.ops());
        popped = layers.showing("j");
        if !popped.is_empty() {
            break;
        }
    }
    assert!(!popped.is_empty(), "no pop-up for the key");
    cat.key(1, KeyCode::J, b"j", t);

    unsafe { catav_set_paused(cat.0, true) };
    let flush = layers.apply(&cat.ops());
    for handle in &popped {
        assert!(
            flush.contains(&Op::Remove { handle: *handle }),
            "the flush keeps layer {handle}"
        );
    }
    assert!(layers.showing("j").is_empty());
    assert!(texts(&flush).iter().all(|s| !s.contains('j')));
    assert!(cat.inner().session().popups().is_empty());

    // Nothing brings it back: not a frame drawn while paused, nor the frames after.
    for _ in 0..10 {
        t += 1.0 / 30.0;
        cat.step(t);
        assert!(
            texts(&layers.apply(&cat.ops()))
                .iter()
                .all(|s| !s.contains('j'))
        );
    }
    unsafe { catav_set_paused(cat.0, false) };
    for _ in 0..60 {
        t += 1.0 / 30.0;
        cat.step(t);
        assert!(
            texts(&layers.apply(&cat.ops()))
                .iter()
                .all(|s| !s.contains('j'))
        );
    }
    assert!(layers.showing("j").is_empty());
}

/// One JSON per stimulus name in the contract.
#[test]
fn every_stimulus_kind_is_accepted() {
    let cat = Cat::new();
    cat.step(0.0);
    let stimuli = [
        r#"{"type":"activityReport","sinceAnyInput":12.5,"sinceKeyboard":30}"#,
        r#"{"type":"localTime","month":12,"day":24,"secondsIntoDay":64800,"southern":false,"utcOffset":3600,"zoneLatitude":50.45,"zoneLongitude":30.52,"daylightSaving":false}"#,
        r#"{"type":"localTime","month":6,"day":1,"secondsIntoDay":0,"southern":true,"utcOffset":0,"zoneLatitude":null,"zoneLongitude":null,"daylightSaving":true}"#,
        r#"{"type":"secureInputChanged","on":true}"#,
        r#"{"type":"modifiersReported","modifiers":33}"#,
        r#"{"type":"macSlept","duration":3600}"#,
        r#"{"type":"napRequested"}"#,
        r#"{"type":"dragBegan"}"#,
        r#"{"type":"dragEnded"}"#,
        r#"{"type":"headphonesChanged","on":true}"#,
        r#"{"type":"keyboardBacklightChanged","level":0.5}"#,
        r#"{"type":"keyboardBacklightChanged","level":null}"#,
        r#"{"type":"videoPlayingChanged","on":false}"#,
        r#"{"type":"batteryChanged","level":0.2,"charging":true}"#,
        r#"{"type":"batteryChanged","level":null,"charging":false}"#,
        r#"{"type":"audioActivityChanged","musicApp":true,"browser":false,"microphone":false}"#,
        r#"{"type":"activityRequested","name":"wave"}"#,
        r#"{"type":"activityRequested","name":"slowBlink"}"#,
    ];
    let mut names: Vec<&str> = vec![];
    for (i, json) in stimuli.iter().enumerate() {
        let now = 0.1 * (i + 1) as f64;
        assert!(cat.receive(json, now), "refused {json}");
        assert_eq!(cat.inner().session().now(), now, "{json}");
        let v: serde_json::Value = serde_json::from_str(json).unwrap();
        names.push(match v["type"].as_str().unwrap() {
            "activityReport" => "activityReport",
            "localTime" => "localTime",
            "secureInputChanged" => "secureInputChanged",
            "modifiersReported" => "modifiersReported",
            "macSlept" => "macSlept",
            "napRequested" => "napRequested",
            "dragBegan" => "dragBegan",
            "dragEnded" => "dragEnded",
            "headphonesChanged" => "headphonesChanged",
            "keyboardBacklightChanged" => "keyboardBacklightChanged",
            "videoPlayingChanged" => "videoPlayingChanged",
            "batteryChanged" => "batteryChanged",
            "audioActivityChanged" => "audioActivityChanged",
            "activityRequested" => "activityRequested",
            other => panic!("not in the contract: {other}"),
        });
    }
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 14, "every name in the contract");
    cat.step(2.0);
}

/// Review Focus 3: bad input is refused, changes nothing and never crashes.
#[test]
fn bad_input_is_refused() {
    // Setups.
    let bad_setups = [
        "",
        "{",
        "[]",
        "null",
        r#"{"layout":"ansi"}"#,
        &setup(240.0).replace("ansi", "dvorak"),
        &setup(240.0).replace("\"ink\"", "\"tabby\""),
        &setup(240.0).replace("\"increaseContrast\":false", "\"increaseContrast\":0"),
        &setup(0.0),
        &setup(-180.0),
        &setup(240.0).replace(r#""settings":{}"#, r#""settings":{"bogus.key":true}"#),
        &setup(240.0).replace(r#""settings":{}"#, r#""settings":{"sleep":3}"#),
        &setup(240.0).replace(
            r#""settings":{}"#,
            r#""settings":{"sleep.fallAsleepAfter":true}"#,
        ),
        &setup(240.0).replace(r#""settings":{}"#, r#""settings":{"sleep.bedtime":7}"#),
        &setup(240.0).replace(
            r#""settings":{}"#,
            r#""settings":{"sleep.fallAsleepAfter":"10"}"#,
        ),
        &setup(240.0).replace("300", "1e999"),
        // No setting comes near 1e9 (the brain turns some into integers).
        &setup(240.0).replace("300", "2e9"),
        &setup(240.0).replace(r#""settings":{}"#, r#""settings":{"routines.often":1e10}"#),
        // The core cat can't be switched off.
        &setup(240.0).replace(r#""settings":{}"#, r#""settings":{"core":false}"#),
    ];
    for s in bad_setups {
        assert!(
            unsafe { catav_cat_new(c(s).as_ptr(), 1) }.is_null(),
            "accepted {s}"
        );
    }
    assert!(unsafe { catav_cat_new(ptr::null(), 1) }.is_null());
    let not_utf8 = CString::new(vec![b'{', 0xFF, 0xFE, b'}']).unwrap();
    assert!(unsafe { catav_cat_new(not_utf8.as_ptr(), 1) }.is_null());

    // Null handles: no-ops, false, NULL or zero.
    let null: *mut CatavCat = ptr::null_mut();
    let event = CatavKeyEvent {
        kind: 0,
        flags_down: false,
        code: KeyCode::J.0,
        is_repeat: false,
        modifiers: 0,
    };
    let json = c(r#"{"type":"napRequested"}"#);
    unsafe {
        let info = catav_step(null, 1.0, 2, 1.0, 1.0);
        assert_eq!(
            (
                info.fps_min,
                info.fps_max,
                info.fps_preferred,
                info.purring,
                info.now
            ),
            (0.0, 0.0, 0.0, false, 0.0)
        );
        let bytes = catav_layer_ops(null);
        assert!(bytes.ptr.is_null() && bytes.len == 0);
        catav_layer_resync(null);
        catav_handle_key(null, event, c("j").as_ptr(), 1.0);
        assert!(!catav_receive(null, json.as_ptr(), 1.0));
        assert!(!catav_set_config(
            null,
            c(r#"{"settings":{},"mirroringPaused":false}"#).as_ptr()
        ));
        assert!(!catav_set_theme(null, c(INK).as_ptr()));
        assert!(!catav_set_labels(null, c("{}").as_ptr()));
        catav_set_physical_layout(null, 1);
        catav_set_width(null, 180.0);
        catav_set_paused(null, true);
        catav_set_show_popups(null, false);
        catav_set_reduce_motion(null, true);
        catav_set_bedtime(null, true);
        catav_set_grabbable(null, true);
        assert!(catav_cat_mode(null).is_null());
        catav_advance(null, 1.0, 30.0);
        catav_cat_free(null);
        catav_string_free(ptr::null_mut());
    }

    let cat = Cat::new();
    let last = cat.step(0.5);
    cat.ops();
    let session_now = || cat.inner().session().now();

    // Non-finite times: the last info, nothing stepped.
    for now in [f64::NAN, f64::INFINITY, -f64::INFINITY] {
        let info = unsafe { catav_step(cat.0, now, 2, 50.0, 50.0) };
        assert_eq!(
            (
                info.fps_min,
                info.fps_max,
                info.fps_preferred,
                info.purring,
                info.now
            ),
            (
                last.fps_min,
                last.fps_max,
                last.fps_preferred,
                last.purring,
                last.now
            )
        );
        assert_eq!(session_now(), 0.5);
        assert!(cat.ops().is_empty(), "stepped at {now}");
        assert!(!cat.receive(r#"{"type":"napRequested"}"#, now));
        cat.key(0, KeyCode::J, b"j", now);
        unsafe { catav_advance(cat.0, now, 30.0) };
        unsafe { catav_advance(cat.0, 1.0, now) };
        assert_eq!(session_now(), 0.5);
    }
    assert_eq!(
        cat.inner().session().cat().brain.facts().last_key_at,
        -f64::INFINITY,
        "a key at a non-finite time was taken"
    );
    // A pointer that isn't a number is not sent; the step still runs.
    let info = unsafe { catav_step(cat.0, 0.6, 2, f64::NAN, 10.0) };
    assert_eq!(info.now, 0.6);
    let info = unsafe { catav_step(cat.0, 0.65, 9, 10.0, 10.0) };
    assert_eq!(info.now, 0.65);
    unsafe { catav_advance(cat.0, 0.0, 30.0) };
    unsafe { catav_advance(cat.0, -1.0, 30.0) };
    unsafe { catav_advance(cat.0, 1.0, 0.0) };
    unsafe { catav_advance(cat.0, 1e12, 60.0) };
    assert_eq!(session_now(), 0.65);

    // Stimuli.
    for json in [
        "",
        "{",
        "[]",
        r#"{"type":"bogus"}"#,
        r#"{"on":true}"#,
        r#"{"type":"secureInputChanged"}"#,
        r#"{"type":"secureInputChanged","on":"yes"}"#,
        r#"{"type":"activityReport","sinceAnyInput":-1e999,"sinceKeyboard":0}"#,
        r#"{"type":"modifiersReported","modifiers":256}"#,
        r#"{"type":"localTime","month":13,"day":1,"secondsIntoDay":0,"southern":false,"utcOffset":0,"daylightSaving":false}"#,
        r#"{"type":"activityRequested","name":"moonwalk"}"#,
        r#"{"type":"pointerMoved","overCat":true}"#,
        r#"{"type":"transientInputReset"}"#,
    ] {
        assert!(!cat.receive(json, 0.7), "accepted {json}");
        assert_eq!(session_now(), 0.65, "{json}");
    }
    assert!(!unsafe { catav_receive(cat.0, ptr::null(), 0.7) });
    assert!(!unsafe { catav_receive(cat.0, not_utf8.as_ptr(), 0.7) });

    // Settings.
    unsafe {
        assert!(!catav_set_config(cat.0, ptr::null()));
        assert!(!catav_set_config(cat.0, c("{").as_ptr()));
        assert!(!catav_set_config(
            cat.0,
            c(r#"{"settings":{"nope":true},"mirroringPaused":false}"#).as_ptr()
        ));
        assert!(!catav_set_theme(cat.0, c(r#"{"fur":"ink"}"#).as_ptr()));
        assert!(!catav_set_theme(cat.0, ptr::null()));
        assert!(!catav_set_labels(cat.0, c(r#"{"J":"J"}"#).as_ptr()));
        assert!(!catav_set_labels(cat.0, c(r#"{"70000":"J"}"#).as_ptr()));
        assert!(!catav_set_labels(cat.0, c(r#"{"38":7}"#).as_ptr()));
        assert!(!catav_set_labels(cat.0, c("[]").as_ptr()));
        // An unknown layout or a width that isn't one changes nothing.
        catav_set_physical_layout(cat.0, 3);
        catav_set_physical_layout(cat.0, 255);
        for pt in [f64::NAN, f64::INFINITY, 0.0, -140.0] {
            catav_set_width(cat.0, pt);
        }
    }
    assert_eq!(
        cat.inner().session().cat().geometry().layout,
        PhysicalLayout::Ansi
    );
    assert_eq!(cat.inner().renderer().cat().display_scale(), 1.2);
    assert_eq!(catav_demo_key_code(0xD800), -1);
    assert_eq!(catav_demo_key_code(0x11_0000), -1);
    assert_eq!(catav_demo_key_code(u32::from('€')), -1);
    assert_eq!(catav_demo_key_code(u32::from('j')), i32::from(KeyCode::J.0));
    assert_eq!(catav_demo_key_code(u32::from('J')), i32::from(KeyCode::J.0));

    // An event kind that isn't one is dropped.
    cat.key(7, KeyCode::J, b"j", 0.7);
    assert_eq!(
        cat.inner().session().cat().brain.facts().last_key_at,
        -f64::INFINITY
    );

    // Characters that aren't UTF-8 are none: the key counts, nothing pops.
    cat.key(0, KeyCode::J, &[0xFF, 0xFE], 0.7);
    assert_eq!(cat.inner().session().cat().brain.facts().last_key_at, 0.7);
    let mut layers = Layers::default();
    unsafe { catav_layer_resync(cat.0) };
    for i in 1..=60 {
        cat.step(0.7 + f64::from(i) / 60.0);
        let ops = layers.apply(&cat.ops());
        assert!(cat.inner().session().popups().is_empty());
        for s in texts(&ops) {
            assert!(!s.contains('\u{FFFD}'), "{s:?}");
        }
    }

    // Huge finite times and coordinates: a time beyond ±1e9 s is refused like a NaN (nothing
    // steps, no ops, the last info comes back); a huge pointer is sent as none. No infinity
    // reaches the op stream (its writer asserts in debug builds).
    let last = unsafe { catav_step(cat.0, 2.0, 0, 0.0, 0.0) };
    cat.ops();
    for now in [1e300, f64::MAX, -f64::MAX, 1e9 + 1.0] {
        let info = unsafe { catav_step(cat.0, now, 2, 1e308, -1e308) };
        assert_eq!(info.now, last.now, "refused: the last info");
        assert!(cat.ops().is_empty(), "a refused step emits no ops");
    }
    for pt in [1e308, -1e308, 1e6 + 1.0] {
        let info = unsafe { catav_step(cat.0, 3.0, 2, pt, 1.0) };
        assert_eq!(info.now, 3.0);
        decode(&cat.ops()).unwrap();
        let info = unsafe { catav_step(cat.0, 4.0, 2, 1.0, pt) };
        assert_eq!(info.now, 4.0);
        decode(&cat.ops()).unwrap();
    }
    unsafe {
        catav_handle_key(cat.0, event, c("j").as_ptr(), 1e300);
        assert!(!catav_receive(
            cat.0,
            c(r#"{"type":"napRequested"}"#).as_ptr(),
            1e300
        ));
        catav_advance(cat.0, 1e300, 1e-300);
        catav_set_width(cat.0, 1e300);
    }
    let info = unsafe { catav_step(cat.0, 5.0, 0, 0.0, 0.0) };
    assert_eq!(info.now, 5.0);
    decode(&cat.ops()).unwrap();
    assert!(!cat.mode().is_empty());
}

// MARK: - Configuration

#[test]
fn physical_layout_change_updates_both_owners() {
    let cat = Cat::new();
    cat.step(0.0);
    cat.ops();
    let same = |a: &KeyboardGeometry, b: &KeyboardGeometry| {
        a.layout == b.layout && a.keys == b.keys && a.size == b.size && a.strip_rect == b.strip_rect
    };
    for (byte, layout) in [
        (1, PhysicalLayout::Iso),
        (2, PhysicalLayout::Jis),
        (0, PhysicalLayout::Ansi),
    ] {
        unsafe { catav_set_physical_layout(cat.0, byte) };
        let want = KeyboardGeometry::make(layout);
        assert!(
            same(cat.inner().session().cat().geometry(), &want),
            "{layout:?}"
        );
        assert!(same(cat.inner().renderer().geometry(), &want), "{layout:?}");
        cat.step(0.1 * f64::from(byte + 1));
        assert!(!cat.ops().is_empty(), "{layout:?}: the keyboard is redrawn");
    }
}

/// Review Focus 4: key labels fade as at today's sizes: none at Small (140 pt), quiet at Medium
/// (180 pt), full at Large (240 pt).
#[test]
fn width_sets_label_opacity() {
    let cat = Cat::with(&setup(140.0));
    let mut layers = Layers::default();
    let mut t = 0.0;
    let mut label_opacity = |cat: &Cat| {
        t += 1.0 / 30.0;
        cat.step(t);
        layers.apply(&cat.ops());
        let q = layers.showing("Q");
        assert_eq!(q.len(), 1, "one Q label");
        let parent = layers.parent(q[0]).expect("the label's group");
        layers.opacity[&parent]
    };
    assert_eq!(label_opacity(&cat), 0.0);
    for (width, opacity) in [(180.0, 0.55), (240.0, 1.0), (140.0, 0.0), (180.0, 0.55)] {
        unsafe { catav_set_width(cat.0, width) };
        assert_eq!(label_opacity(&cat), opacity, "at {width} pt");
    }
}

/// `catav.theme` as CatKit's `JSONEncoder` writes `CatTheme.ink` and a calico (printed by
/// `JSONEncoder().encode(_:)` over `CatKit/Render/CatTheme.swift`; Swift's key order varies
/// from run to run).
const SWIFT_INK: &str = r#"{"eyes":"gold","accessory":"none","increaseContrast":false,"fur":"ink","keyboard":"spaceGray"}"#;
const SWIFT_CALICO: &str = r#"{"eyes":"blue","fur":"calico","increaseContrast":true,"accessory":"bowTie","keyboard":"midnight"}"#;

#[test]
fn theme_json_matches_swifts_codable() {
    let ink: CatTheme = serde_json::from_str(SWIFT_INK).unwrap();
    assert_eq!(ink, CatTheme::INK);
    let calico: CatTheme = serde_json::from_str(SWIFT_CALICO).unwrap();
    assert_eq!(
        calico,
        CatTheme {
            fur: FurColor::Calico,
            eyes: EyeColor::Blue,
            accessory: Accessory::BowTie,
            keyboard: KeyboardFinish::Midnight,
            increase_contrast: true,
        }
    );
    for (theme, swift) in [(ink, SWIFT_INK), (calico, SWIFT_CALICO)] {
        let ours: serde_json::Value = serde_json::to_value(theme).unwrap();
        let theirs: serde_json::Value = serde_json::from_str(swift).unwrap();
        assert_eq!(ours, theirs, "the same keys and values");
    }
    // Every case is its raw value.
    for fur in FurColor::ALL {
        for eyes in EyeColor::ALL {
            for accessory in Accessory::ALL {
                for keyboard in KeyboardFinish::ALL {
                    let theme = CatTheme {
                        fur,
                        eyes,
                        accessory,
                        keyboard,
                        increase_contrast: false,
                    };
                    let v = serde_json::to_value(theme).unwrap();
                    assert_eq!(v["fur"], fur.raw_value());
                    assert_eq!(v["eyes"], eyes.raw_value());
                    assert_eq!(v["accessory"], accessory.raw_value());
                    assert_eq!(v["keyboard"], keyboard.raw_value());
                    assert_eq!(serde_json::from_value::<CatTheme>(v).unwrap(), theme);
                }
            }
        }
    }

    let cat = Cat::new();
    cat.step(0.0);
    cat.ops();
    unsafe {
        assert!(catav_set_theme(cat.0, c(SWIFT_CALICO).as_ptr()));
        cat.step(0.1);
        assert!(!cat.ops().is_empty(), "the calico is drawn");
        assert!(catav_set_theme(cat.0, c(SWIFT_INK).as_ptr()));
        // As Swift's decoder: every key is needed, unknown raw values are refused, extra keys
        // are ignored.
        assert!(!catav_set_theme(
            cat.0,
            c(&SWIFT_INK.replace(r#""increaseContrast":false,"#, "")).as_ptr()
        ));
        assert!(!catav_set_theme(
            cat.0,
            c(&SWIFT_INK.replace("ink", "tabby")).as_ptr()
        ));
        assert!(catav_set_theme(
            cat.0,
            c(&SWIFT_INK.replace('}', r#","sparkle":true}"#)).as_ptr()
        ));
    }
}

#[test]
fn settings_and_labels_reach_the_cat() {
    let cat = Cat::new();
    cat.step(0.0);
    unsafe {
        assert!(catav_set_config(
            cat.0,
            c(r#"{"settings":{"sleep":false,"sleep.fallAsleepAfter":60,"sleep.bedtime":true,"routines.often":2,"nightEyes.latitude":50.4},"mirroringPaused":true,"sleepDelay":90}"#)
                .as_ptr()
        ));
    }
    let config = cat.inner().session().cat().brain.config().clone();
    assert!(config.mirroring_paused);
    assert_eq!(
        config.sleep_delay(),
        90.0,
        "sleepDelay wins over the setting"
    );
    let entries = config.modules.entries();
    assert!(entries.iter().any(|(k, _)| k == "sleep"), "{entries:?}");
    assert!(
        entries.iter().any(|(k, _)| k == "routines.often"),
        "{entries:?}"
    );
    assert!(
        entries.iter().any(|(k, _)| k == "nightEyes.latitude"),
        "{entries:?}"
    );

    unsafe {
        assert!(catav_set_labels(
            cat.0,
            c(r#"{"38":"Й","12":"Q"}"#).as_ptr()
        ));
    }
    let mut layers = Layers::default();
    unsafe { catav_layer_resync(cat.0) };
    cat.step(0.1);
    layers.apply(&cat.ops());
    assert_eq!(layers.showing("Й").len(), 1);

    let entries = || cat.inner().session().cat().brain.config().modules.entries();
    let before = entries();
    unsafe {
        assert!(catav_set_config(
            cat.0,
            c(r#"{"settings":{},"mirroringPaused":false}"#).as_ptr()
        ));
    }
    assert!(entries().is_empty());
    assert_ne!(before, entries());
}
