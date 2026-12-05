//! One cat (Review Focus 5): a second launch finds the first, asks it for Settings (which also
//! shows the cat, map G18), and ends.
//! Linux: an abstract Unix socket named for the user; Windows: a named mutex, then `WM_COPYDATA`
//! to the first's message window. The test runs two processes, as two launches are: this test
//! binary again, as the second.

use catav_desktop::instance::{COPYDATA_TAG, Request, from_copydata, instance_name, to_copydata};
#[cfg(any(windows, target_os = "linux"))]
use catav_desktop::instance::{Claim, claim};
#[cfg(any(windows, target_os = "linux"))]
use std::process::Command;
#[cfg(any(windows, target_os = "linux"))]
use std::sync::mpsc;
#[cfg(any(windows, target_os = "linux"))]
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The child's environment variable: the instance name to claim as the second launch.
#[cfg(any(windows, target_os = "linux"))]
const CHILD: &str = "CATAV_TEST_SECOND_INSTANCE";

/// A name of this run's own, so a cat running on the machine (or another test run) isn't it.
#[cfg(any(windows, target_os = "linux"))]
fn test_name() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let base = format!("catav-test-{}-{nanos}", std::process::id());
    if cfg!(windows) {
        format!("Local\\{base}")
    } else {
        base
    }
}

/// Review Focus 5 and map G18: the first launch claims the name and listens; a second process
/// claiming the same name is told it is the second (it signalled the first, and ends with 0),
/// and the first is asked for Settings, once (the app's loop gets it as
/// `UserEvent::Instance(Request::Settings)`: Settings opens and the cat shows). A third claim,
/// after, does the same.
#[cfg(any(windows, target_os = "linux"))]
#[test]
fn second_launch_opens_settings() {
    let name = test_name();
    let listener = match claim(&name) {
        Claim::First(listener) => listener,
        Claim::Signalled => panic!("a first launch found another"),
        Claim::Unavailable(why) => panic!("no single instance: {why}"),
    };
    let (tx, rx) = mpsc::channel();
    listener
        .spawn(move |request| tx.send(request).is_ok())
        .expect("the listener's thread");

    for launch in ["second", "third"] {
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "second_launch_child",
                "--include-ignored",
                "--quiet",
            ])
            .env(CHILD, &name)
            .stdout(std::process::Stdio::null())
            .status()
            .expect("the second process");
        assert!(status.success(), "the {launch} launch: {status}");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(10)),
            Ok(Request::Settings),
            "the {launch} launch's request"
        );
    }
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
}

/// The second launch, run as its own process by `second_launch_opens_settings` (ignored on its
/// own): it claims the name, which the first holds.
#[cfg(any(windows, target_os = "linux"))]
#[test]
#[ignore = "the second process of second_launch_opens_settings"]
fn second_launch_child() {
    let Ok(name) = std::env::var(CHILD) else {
        return;
    };
    match claim(&name) {
        Claim::Signalled => {}
        Claim::First(_) => panic!("the second launch claimed the name"),
        Claim::Unavailable(why) => panic!("no single instance: {why}"),
    }
}

/// What the second launch says, as bytes on the socket and as `WM_COPYDATA`'s tag and data:
/// "settings", and nothing else is taken (another tag, other bytes, phase 4a's "show", a
/// request too long).
#[test]
fn requests_round_trip() {
    let (tag, bytes) = to_copydata(Request::Settings);
    assert_eq!(tag, COPYDATA_TAG);
    assert_eq!(bytes, b"settings");
    assert_eq!(from_copydata(tag, bytes), Some(Request::Settings));
    assert_eq!(from_copydata(tag + 1, bytes), None);
    assert_eq!(from_copydata(tag, b"hide"), None);
    assert_eq!(from_copydata(tag, b"show"), None);
    assert_eq!(from_copydata(tag, b""), None);
    assert_eq!(
        Request::parse(Request::Settings.bytes()),
        Some(Request::Settings)
    );
    assert_eq!(Request::parse(b"settings\n"), Some(Request::Settings));
    assert_eq!(Request::parse(b"settings please"), None);
    assert_eq!(Request::parse(&[b's'; 4096]), None);
}

/// The name is the user's: on Linux the uid (`catav-1000`), on Windows the session's `Local\`
/// namespace and the user's SID or name; never the machine's alone.
#[test]
fn the_name_is_the_users() {
    assert_eq!(instance_name("1000", false), "catav-1000");
    assert_eq!(
        instance_name("S-1-5-21-1-2-3-1001", true),
        "Local\\Catav-S-1-5-21-1-2-3-1001"
    );
    // A backslash would open another namespace; it isn't kept.
    assert_eq!(instance_name("DOMAIN\\me", true), "Local\\Catav-DOMAIN_me");
}
