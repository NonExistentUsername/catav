//! `GoldenRunner`'s `num`, `trace` and `line`, and `GoldenFormat`: the canonical trace text.
//!
//! `play` is the one tick loop. `trace` plays a golden scenario with it, and `module_trace` plays a
//! cat for the module traces, writing each tick with `module_line`: the golden line, then the
//! props, and the decisions' `why` and `redirect`.

use super::events::{GoldenRunner, Timed};
use super::scenarios::GoldenScenario;
use catav_core::animation::pose::Pose;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::Gaze;
use catav_core::behavior::decision::Decision;
use catav_core::behavior::key_mirror::PawCommand;
use catav_core::behavior::paw_planner::Paw;
use catav_core::cat::{Cat, CatFrame};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};

/// C's `printf("%.17g")`.
pub fn num(v: f64) -> String {
    if v.is_nan() {
        return "nan".to_string();
    }
    if v.is_infinite() {
        return if v < 0.0 { "-inf" } else { "inf" }.to_string();
    }
    let trim = |s: &str| -> String {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s.to_string()
        }
    };
    let s = format!("{v:.16e}");
    let (mantissa, exp) = s.split_once('e').expect("exponent");
    let x: i32 = exp.parse().expect("exponent digits");
    if !(-4..17).contains(&x) {
        let sign = if x < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(mantissa), x.abs())
    } else {
        trim(&format!("{:.*}", (16 - x) as usize, v))
    }
}

fn paw_letter(p: Paw) -> &'static str {
    if p == Paw::Left { "L" } else { "R" }
}

fn codes(keys: &[KeyCode]) -> String {
    if keys.is_empty() {
        "-".to_string()
    } else {
        keys.iter()
            .map(|k| k.0.to_string())
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// `GoldenFormat.columns`: frozen with the fixtures.
pub fn columns(p: &Pose) -> [f64; 24] {
    [
        p.body_lean,
        p.body_lift,
        p.body_squash,
        p.breath,
        p.head_offset.dx,
        p.head_offset.dy,
        p.head_tilt,
        p.ear_l,
        p.ear_r,
        p.eye_open,
        p.pupil,
        p.gaze.dx,
        p.gaze.dy,
        p.mouth_open,
        p.tongue,
        p.whiskers,
        p.lid_tilt,
        p.eye_smile,
        p.paw_scale,
        p.shoulder_lift,
        p.tail_base,
        p.tail_curl,
        p.cover_eyes,
        p.tail_tuck,
    ]
}

/// `GoldenFormat.added`: a pose channel added later, written at the line's end as `name value`
/// only while non-zero.
pub fn added(p: &Pose) -> [(&'static str, f64); 1] {
    [("duck", p.duck)]
}

/// One canonical line per tick.
pub fn line(t: f64, frame: &CatFrame) -> String {
    let out = &frame.output;
    let pose = &frame.pose;
    let mut tok: Vec<String> = vec![
        num(t),
        out.mode.to_string(),
        out.started_activity
            .as_ref()
            .map_or("-".to_string(), |a| a.name.to_string()),
    ];
    tok.push(if out.gestures.is_empty() {
        "-".to_string()
    } else {
        out.gestures
            .iter()
            .map(|g| g.to_string())
            .collect::<Vec<_>>()
            .join(",")
    });
    if out.paw_commands.is_empty() {
        tok.push("-".to_string());
    }
    for c in &out.paw_commands {
        match c {
            PawCommand::Press {
                paw,
                target,
                hold,
                is_return,
                code,
            } => tok.extend([
                "press".to_string(),
                paw_letter(*paw).to_string(),
                num(target.x),
                num(target.y),
                if *hold { "1" } else { "0" }.to_string(),
                if *is_return { "1" } else { "0" }.to_string(),
                code.0.to_string(),
            ]),
            PawCommand::Release { paw, code } => tok.extend([
                "release".to_string(),
                paw_letter(*paw).to_string(),
                code.0.to_string(),
            ]),
        }
    }
    match &out.gaze {
        Gaze::Keyboard(p) => tok.extend(["keyboard".to_string(), num(p.x), num(p.y)]),
        Gaze::Pointer(p) => tok.extend(["pointer".to_string(), num(p.x), num(p.y)]),
        Gaze::User => tok.push("user".to_string()),
        Gaze::None => tok.push("none".to_string()),
    }
    tok.push(if out.in_zone { "1" } else { "0" }.to_string());
    tok.push(if out.purring { "1" } else { "0" }.to_string());
    tok.extend(columns(pose).iter().map(|v| num(*v)));
    for pp in [&pose.paw_l, &pose.paw_r] {
        tok.extend([
            num(pp.target.x),
            num(pp.target.y),
            num(pp.shoulder.x),
            num(pp.shoulder.y),
            num(pp.elbow.x),
            num(pp.elbow.y),
            num(pp.press),
        ]);
    }
    tok.extend(pose.tail_angles.iter().map(|a| num(*a)));
    tok.push(if pose.zzz { "1" } else { "0" }.to_string());
    tok.push(codes(&frame.pressed_keys));
    tok.push(codes(&frame.landed_keys));
    for (name, v) in added(pose) {
        if v != 0.0 {
            tok.extend([name.to_string(), num(v)]);
        }
    }
    tok.join(" ")
}

/// The one tick loop: events sorted stably by time and applied once due, then a step per tick
/// at `k / fps`, one `each` line per frame, joined by newlines.
fn play(
    cat: &mut Cat,
    events: &[Timed],
    fps: f64,
    duration: f64,
    each: impl Fn(f64, &CatFrame) -> String,
) -> String {
    // Ordered by time, then by index; stable by time gives that.
    let mut events: Vec<&Timed> = events.iter().collect();
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut next = 0;
    let mut lines: Vec<String> = vec![];
    let mut k = 0u64;
    while (k as f64) / fps <= duration + 1e-9 {
        let t = (k as f64) / fps;
        while next < events.len() && events[next].0 <= t + 1e-9 {
            GoldenRunner::apply(&events[next].1, events[next].0, cat);
            next += 1;
        }
        lines.push(each(t, &cat.step(1.0 / fps, t)));
        k += 1;
    }
    lines.join("\n")
}

/// Plays a scenario and writes one canonical line per tick.
pub fn trace(s: &GoldenScenario) -> String {
    let mut cat = Cat::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        s.config.clone(),
        42,
        0.0,
        BehaviorCatalog::standard(),
    );
    play(&mut cat, &s.events, s.fps, s.duration, line)
}

/// One module-trace line: `line`, then ` | props` and each prop as ` <id>=<fill>/<variant>`
/// (` -` when there are none), then ` why <condition>` for each mode change and
/// ` redirect <activity>` for each request that woke the cat.
pub fn module_line(t: f64, frame: &CatFrame) -> String {
    let out = &frame.output;
    let mut text = format!("{} | props", line(t, frame));
    if out.props.is_empty() {
        text.push_str(" -");
    }
    for p in &out.props {
        text.push_str(&format!(" {}={}/{}", p.id, num(p.fill), p.variant));
    }
    for d in &out.decisions {
        if let Decision::ModeChanged { condition, .. } = d {
            text.push_str(&format!(" why {condition}"));
        }
    }
    for d in &out.decisions {
        if let Decision::Redirected { by, .. } = d {
            text.push_str(&format!(" redirect {by}"));
        }
    }
    text
}

/// `trace`'s loop with decision tracing on, one `module_line` per tick.
pub fn module_trace(mut cat: Cat, events: &[Timed], fps: f64, duration: f64) -> String {
    cat.set_tracing(true);
    play(&mut cat, events, fps, duration, module_line)
}
