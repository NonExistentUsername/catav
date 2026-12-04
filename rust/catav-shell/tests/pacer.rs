//! Frame pacing: the Mac hands the mode's rate to its display link (`CatView.adjustFrameRate`,
//! only on a change, and the first key after a nap raises it at once, `CatView.handle`); the
//! desktop runs idle 20, typing 30, asleep 10 fps, each within the mode's range.

use catav_core::behavior::modes::strategies::FrameRatePreference;
use catav_shell::pacer::{FramePacer, Policy};

const SLEEPING: FrameRatePreference = FrameRatePreference::SLEEPING;
const CALM: FrameRatePreference = FrameRatePreference::CALM;
const ACTIVE: FrameRatePreference = FrameRatePreference::ACTIVE;

/// The user's rates (2026-12-04): asleep 10, idle 20, typing 30, each clamped into the mode's
/// range. SLEEPING (8/12/10) is asleep, ACTIVE (30/60/60: typing, covering the eyes, dragged)
/// is typing, any other preference is idle.
#[test]
fn desktop_policy_rates() {
    let d = Policy::Desktop;
    assert_eq!(FramePacer::target_fps(&SLEEPING, &d), 10.0);
    assert_eq!(FramePacer::target_fps(&CALM, &d), 20.0);
    assert_eq!(FramePacer::target_fps(&ACTIVE, &d), 30.0);
    // Another range: idle's 20, clamped into it.
    let fast = FrameRatePreference::new(40.0, 60.0, 60.0);
    assert_eq!(FramePacer::target_fps(&fast, &d), 40.0);
    let slow = FrameRatePreference::new(5.0, 8.0, 6.0);
    assert_eq!(FramePacer::target_fps(&slow, &d), 8.0);
    // The display link's starting range (15/60/60) is idle.
    assert_eq!(
        FramePacer::target_fps(&FrameRatePreference::new(15.0, 60.0, 60.0), &d),
        20.0
    );
}

/// The Mac's link runs at the preference's preferred rate.
#[test]
fn mac_policy_is_the_preferred_rate() {
    let m = Policy::Mac;
    assert_eq!(FramePacer::target_fps(&SLEEPING, &m), 10.0);
    assert_eq!(FramePacer::target_fps(&CALM, &m), 30.0);
    assert_eq!(FramePacer::target_fps(&ACTIVE, &m), 60.0);
}

/// `adjustFrameRate`: the link's range changes only when the mode's does; a new pacer starts as
/// the link does (15/60/60).
#[test]
fn the_rate_is_handed_on_only_on_a_change() {
    let mut p = FramePacer::new(Policy::Desktop);
    assert_eq!(p.current(), FrameRatePreference::new(15.0, 60.0, 60.0));
    assert_eq!(p.fps(), 20.0);
    assert_eq!(p.on_frame(CALM), Some(20.0));
    assert_eq!(p.on_frame(CALM), None);
    assert_eq!(p.on_frame(ACTIVE), Some(30.0));
    assert_eq!(p.on_frame(SLEEPING), Some(10.0));
    assert_eq!(p.current(), SLEEPING);
    assert_eq!(p.on_frame(SLEEPING), None);
}

/// `CatView.handle`: a key while the link's maximum is under 60 (asleep) raises it to 30/60/60
/// at once, so the first key after a nap doesn't wait for a slow frame; not while paused, and
/// not when the range already reaches 60.
#[test]
fn the_first_key_after_a_nap_raises_the_rate_at_once() {
    for (policy, woken) in [(Policy::Desktop, 30.0), (Policy::Mac, 60.0)] {
        let mut p = FramePacer::new(policy);
        p.on_frame(SLEEPING);
        assert_eq!(p.on_key(), Some(woken));
        assert_eq!(p.current(), ACTIVE);
        assert_eq!(p.on_key(), None, "already awake");
        // The next frame hands on the mode's own rate again.
        assert_eq!(
            p.on_frame(SLEEPING),
            Some(FramePacer::target_fps(&SLEEPING, &policy))
        );

        p.on_frame(CALM);
        assert_eq!(p.on_key(), None, "CALM reaches 60");

        p.on_frame(SLEEPING);
        p.set_paused(true);
        assert!(p.is_paused());
        assert_eq!(p.on_key(), None, "no frames while paused");
        assert_eq!(p.current(), SLEEPING);
        p.set_paused(false);
        assert_eq!(p.on_key(), Some(woken));
    }
}
