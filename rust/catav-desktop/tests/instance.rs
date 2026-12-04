//! One cat (Review Focus 5): a second launch finds the first, tells it to show itself, and ends.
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

/// Review Focus 5: the first launch claims the name and listens; a second process claiming the
/// same name is told it is the second (it signalled the first, and ends with 0), and the first
/// is asked to show itself, once. A third claim, after, does the same.
#[cfg(any(windows, target_os = "linux"))]
#[test]
fn second_instance_signals_the_first() {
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
            Ok(Request::Show),
            "the {launch} launch's request"
        );
    }
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
}

/// The second launch, run as its own process by `second_instance_signals_the_first` (ignored on
/// its own): it claims the name, which the first holds.
#[cfg(any(windows, target_os = "linux"))]
#[test]
#[ignore = "the second process of second_instance_signals_the_first"]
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
/// "show", and nothing else is taken (another tag, other bytes, a request too long).
#[test]
fn requests_round_trip() {
    let (tag, bytes) = to_copydata(Request::Show);
    assert_eq!(tag, COPYDATA_TAG);
    assert_eq!(from_copydata(tag, bytes), Some(Request::Show));
    assert_eq!(from_copydata(tag + 1, bytes), None);
    assert_eq!(from_copydata(tag, b"hide"), None);
    assert_eq!(from_copydata(tag, b""), None);
    assert_eq!(Request::parse(Request::Show.bytes()), Some(Request::Show));
    assert_eq!(Request::parse(b"show\n"), Some(Request::Show));
    assert_eq!(Request::parse(b"show please"), None);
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
