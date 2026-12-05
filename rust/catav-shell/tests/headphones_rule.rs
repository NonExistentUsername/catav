//! The headphones rule (`MacShell/Senses/HeadphonesDetection.swift`): which output devices mean
//! the sound goes to something worn.

use catav_shell::senses::{Transport, is_headphones};

#[test]
fn headphones_rule_matches_the_mac() {
    // Built-in: the jack's data source, or a worn word in the name.
    assert!(is_headphones(Transport::BuiltIn, true, "Speakers"));
    assert!(is_headphones(
        Transport::BuiltIn,
        false,
        "External Headphones"
    ));
    assert!(!is_headphones(
        Transport::BuiltIn,
        false,
        "MacBook Pro Speakers"
    ));
    // Bluetooth: always, a speaker too.
    assert!(is_headphones(Transport::Bluetooth, false, "JBL Flip"));
    assert!(is_headphones(Transport::Bluetooth, false, ""));
    // USB: by name only, whatever the data source says.
    assert!(is_headphones(Transport::Usb, false, "Logitech USB Headset"));
    assert!(is_headphones(Transport::Usb, false, "Apple EARPHONE"));
    assert!(is_headphones(Transport::Usb, false, "My Earbuds"));
    assert!(is_headphones(Transport::Usb, false, "AirPods Max"));
    assert!(!is_headphones(Transport::Usb, false, "Studio Monitor"));
    assert!(!is_headphones(Transport::Usb, true, "Studio Monitor"));
    // Anything else (HDMI, AirPlay): no, whatever it is called.
    assert!(!is_headphones(Transport::Other, false, "HDMI"));
    assert!(!is_headphones(Transport::Other, true, "Headphones"));
}
