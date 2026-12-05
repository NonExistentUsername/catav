//! Keycap labels in the person's layout: the table's inverse, the labeler that keeps them up to
//! date behind the password gate, and the remembered ISO keyboard.

use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
use catav_desktop::keys::table::{self, evdev_codes as ev};
use catav_desktop::keys::{LabelSource, Labeler, layout_of};
use catav_desktop::store::Store;
use catav_shell::app::Desktop;
use catav_shell::form::{self, Change};
use std::cell::Cell;
use std::rc::Rc;

/// The X server's keymap is one for all tests: those that change it take turns.
#[cfg(target_os = "linux")]
static X_SERVER: std::sync::Mutex<()> = std::sync::Mutex::new(());

const LAYOUTS: [PhysicalLayout; 2] = [PhysicalLayout::PcAnsi, PhysicalLayout::PcIso];

#[test]
fn scancodes_round_trip() {
    let mut seen = 0;
    for layout in LAYOUTS {
        // Every physical key of the table, found through its Windows code and its evdev code.
        for scancode in 0..0x100u16 {
            for extended in [false, true] {
                let Some(code) = table::from_scancode(scancode, extended, layout) else {
                    continue;
                };
                let back = table::to_scancode(code, layout)
                    .unwrap_or_else(|| panic!("no scan code for {code:?} on {layout:?}"));
                assert_eq!(table::from_scancode(back.0, back.1, layout), Some(code));
                seen += 1;
            }
        }
        for evdev in 0..0x100u16 {
            let Some(code) = table::from_evdev(evdev, layout) else {
                continue;
            };
            let back = table::to_evdev(code, layout)
                .unwrap_or_else(|| panic!("no evdev code for {code:?} on {layout:?}"));
            assert_eq!(table::from_evdev(back, layout), Some(code));
            seen += 1;
        }
    }
    assert!(seen > 200, "the table was walked: {seen}");
    // The top-left key is the section sign on ISO, the grave on ANSI; ISO's grave is left of Z.
    assert_eq!(
        table::to_evdev(KeyCode::GRAVE, PhysicalLayout::PcAnsi),
        Some(ev::KEY_GRAVE)
    );
    assert_eq!(
        table::to_evdev(KeyCode::GRAVE, PhysicalLayout::PcIso),
        Some(ev::KEY_102ND)
    );
    assert_eq!(
        table::to_evdev(KeyCode::ISO_SECTION, PhysicalLayout::PcIso),
        Some(ev::KEY_GRAVE)
    );
    assert_eq!(
        table::to_evdev(KeyCode::ISO_SECTION, PhysicalLayout::PcAnsi),
        None
    );
    assert_eq!(
        table::to_scancode(KeyCode::RIGHT_OPTION, PhysicalLayout::PcAnsi),
        Some((0x38, true))
    );
}

/// A fake OS with a German layout, and a switch to say the layout changed.
struct Fake {
    german: Rc<Cell<bool>>,
    changed: Rc<Cell<bool>>,
    asked: Rc<Cell<usize>>,
}

impl LabelSource for Fake {
    fn label(&mut self, code: KeyCode, _layout: PhysicalLayout) -> Option<String> {
        self.asked.set(self.asked.get() + 1);
        let german = self.german.get();
        Some(
            match code {
                KeyCode::Y if german => "z",
                KeyCode::Z if german => "y",
                KeyCode::SEMICOLON if german => "ö",
                KeyCode::Y => "y",
                KeyCode::Z => "z",
                KeyCode::SEMICOLON => ";",
                _ => return None,
            }
            .to_string(),
        )
    }

    fn changed(&mut self) -> bool {
        self.changed.take()
    }
}

struct Handles {
    german: Rc<Cell<bool>>,
    changed: Rc<Cell<bool>>,
    asked: Rc<Cell<usize>>,
}

fn fake(german: bool) -> (Labeler<Fake>, Handles) {
    let h = Handles {
        german: Rc::new(Cell::new(german)),
        changed: Rc::new(Cell::new(false)),
        asked: Rc::new(Cell::new(0)),
    };
    let source = Fake {
        german: h.german.clone(),
        changed: h.changed.clone(),
        asked: h.asked.clone(),
    };
    (Labeler::new(source), h)
}

#[test]
fn labels_follow_the_layout() {
    let (mut labeler, _) = fake(true);
    let labels = labeler
        .refresh(PhysicalLayout::PcAnsi, false, false)
        .expect("the first look makes the labels");
    // The key at the US Y position types z on a German keyboard: its cap says Z.
    assert_eq!(labels.get(&KeyCode::Y).map(String::as_str), Some("Z"));
    assert_eq!(labels.get(&KeyCode::Z).map(String::as_str), Some("Y"));
    assert_eq!(
        labels.get(&KeyCode::SEMICOLON).map(String::as_str),
        Some("Ö")
    );
    // A key the OS has nothing for keeps its US label; the space bar is blank.
    assert_eq!(labels.get(&KeyCode::Q).map(String::as_str), Some("Q"));
    assert_eq!(labels.get(&KeyCode::SPACE).map(String::as_str), Some(""));
    assert_eq!(labeler.current(), labels);
}

#[test]
fn a_layout_change_relabels() {
    let (mut labeler, h) = fake(false);
    let us = labeler
        .refresh(PhysicalLayout::PcAnsi, false, false)
        .unwrap();
    assert_eq!(us.get(&KeyCode::Y).map(String::as_str), Some("Y"));
    // Nothing changed: nothing to do.
    assert!(
        labeler
            .refresh(PhysicalLayout::PcAnsi, false, true)
            .is_none()
    );
    // The person switches layout. The OS is asked on the slow tick only.
    h.german.set(true);
    h.changed.set(true);
    assert!(
        labeler
            .refresh(PhysicalLayout::PcAnsi, false, false)
            .is_none()
    );
    let de = labeler
        .refresh(PhysicalLayout::PcAnsi, false, true)
        .unwrap();
    assert_eq!(de.get(&KeyCode::Y).map(String::as_str), Some("Z"));
    assert!(
        labeler
            .refresh(PhysicalLayout::PcAnsi, false, true)
            .is_none()
    );
    // Learning the ISO keyboard relabels at once, with no tick.
    let iso = labeler
        .refresh(PhysicalLayout::PcIso, false, false)
        .unwrap();
    assert_eq!(iso.get(&KeyCode::Y).map(String::as_str), Some("Z"));
    assert!(
        labeler
            .refresh(PhysicalLayout::PcIso, false, false)
            .is_none()
    );
}

/// The Windows hide shortcut is registered again for the new layout: the labeler says the layout
/// changed, once, on the tick that asked the OS, gated or not (the gate holds the labels back, not
/// the hotkey).
#[test]
fn the_labeler_says_when_the_layout_changed() {
    let (mut labeler, h) = fake(false);
    assert!(!labeler.layout_changed());
    labeler.refresh(PhysicalLayout::PcAnsi, false, true);
    assert!(!labeler.layout_changed());
    h.changed.set(true);
    // Not asked off the tick.
    labeler.refresh(PhysicalLayout::PcAnsi, false, false);
    assert!(!labeler.layout_changed());
    // Asked behind the gate: said, though no label is made.
    assert!(
        labeler
            .refresh(PhysicalLayout::PcAnsi, true, true)
            .is_none()
    );
    assert!(labeler.layout_changed());
    assert!(!labeler.layout_changed(), "once");
}

#[test]
fn no_labels_while_gated() {
    let (mut labeler, h) = fake(false);
    // Shut at the start: nothing is asked of the OS.
    assert!(
        labeler
            .refresh(PhysicalLayout::PcAnsi, true, true)
            .is_none()
    );
    assert_eq!(h.asked.get(), 0);
    // A layout change behind the gate, and an ISO switch: still nothing.
    h.german.set(true);
    h.changed.set(true);
    assert!(
        labeler
            .refresh(PhysicalLayout::PcAnsi, true, true)
            .is_none()
    );
    assert!(
        labeler
            .refresh(PhysicalLayout::PcIso, true, false)
            .is_none()
    );
    assert_eq!(h.asked.get(), 0);
    assert!(labeler.current().is_empty());
    // The gate opens: the pending relabel is applied, with no tick needed.
    let labels = labeler
        .refresh(PhysicalLayout::PcIso, false, false)
        .unwrap();
    assert!(h.asked.get() > 0);
    assert_eq!(labels.get(&KeyCode::Y).map(String::as_str), Some("Z"));
    // Labels made, the gate shutting again asks nothing more.
    let asked = h.asked.get();
    assert!(labeler.refresh(PhysicalLayout::PcIso, true, true).is_none());
    assert_eq!(h.asked.get(), asked);
}

/// Task 2's glue, tested: the cat learns the ISO keyboard through `Change::IsoKeyboard`, the
/// prefs are saved, and a new run starts in `PcIso`.
#[test]
fn iso_is_remembered() {
    let dir = std::env::temp_dir().join(format!("catav-labels-iso-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let desktop = Desktop::new();
    let store = Store::open(&dir).unwrap();
    let mut prefs = store.load_prefs();
    let mut modules = store.load_settings(&desktop);
    assert_eq!(layout_of(&prefs), PhysicalLayout::PcAnsi);

    let effects = form::apply(&desktop, &mut prefs, &mut modules, &Change::IsoKeyboard);
    assert!(effects.layout, "learning ISO changes the cat's keyboard");
    assert_eq!(layout_of(&prefs), PhysicalLayout::PcIso);
    store.save_prefs(&prefs).unwrap();

    let later = Store::open(&dir).unwrap().load_prefs();
    assert!(later.iso_keyboard);
    assert_eq!(layout_of(&later), PhysicalLayout::PcIso);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The real thing on Linux, against an X server (Xvfb in the Docker suite): the labels are the
/// server's keys at their first level, and a change to the server's keymap is seen and followed.
///
/// (The server here can't be given another layout by `setxkbmap` or `xkbcomp`: Debian's Xvfb
/// takes them and keeps its US keymap. A core `ChangeKeyboardMapping`, which the server turns
/// into an XKB map change, is what a keymap change looks like to the labels instead; the group
/// switch of a desktop's layout switcher can't be made here, see the task report.)
#[cfg(target_os = "linux")]
#[test]
fn xkb_keymap_change_changes_labels() {
    let _turn = X_SERVER.lock().unwrap_or_else(|e| e.into_inner());
    use catav_desktop::keys::linux::XkbLabels;
    use std::time::{Duration, Instant};
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::ConnectionExt as _;

    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("skipped: needs an X server");
        return;
    }
    let ansi = PhysicalLayout::PcAnsi;
    let (conn, _) = x11rb::connect(None).unwrap();
    // The X keycodes of the keys at the US Y, Z and ; positions (evdev's plus 8).
    let (y, z, semicolon) = (29u8, 52u8, 47u8);
    let remap = |keycode: u8, lower: u32, upper: u32| {
        conn.change_keyboard_mapping(1, keycode, 2, &[lower, upper])
            .unwrap()
            .check()
            .unwrap();
    };
    // Latin-1 keysyms are their code points.
    let (small_z, big_z, small_y, big_y) = (0x7a, 0x5a, 0x79, 0x59);
    let (o_umlaut, big_o_umlaut) = (0xf6, 0xd6);
    // The server's own keymap is put back when the test ends, whatever happens.
    struct Restore<F: Fn(u8, u32, u32)>(F);
    impl<F: Fn(u8, u32, u32)> Drop for Restore<F> {
        fn drop(&mut self) {
            (self.0)(29, 0x79, 0x59);
            (self.0)(52, 0x7a, 0x5a);
            (self.0)(47, 0x3b, 0x3a);
        }
    }
    let _restore = Restore(&remap);
    remap(y, small_y, big_y);
    remap(z, small_z, big_z);
    remap(semicolon, 0x3b, 0x3a);

    let mut labels = XkbLabels::new();
    let mut text = |code| labels.label(code, ansi);
    assert_eq!(text(KeyCode::Y).as_deref(), Some("y"));
    assert_eq!(text(KeyCode::Z).as_deref(), Some("z"));
    assert_eq!(text(KeyCode::SEMICOLON).as_deref(), Some(";"));
    // The events of the keymap above and of the server's start may still be on their way.
    std::thread::sleep(Duration::from_millis(300));
    let _ = labels.changed();
    assert!(!labels.changed(), "nothing more happened");

    // The person's keymap becomes a German one.
    remap(y, small_z, big_z);
    remap(z, small_y, big_y);
    remap(semicolon, o_umlaut, big_o_umlaut);
    conn.flush().unwrap();
    let until = Instant::now() + Duration::from_secs(3);
    let mut seen = false;
    while !seen && Instant::now() < until {
        seen = labels.changed();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(seen, "the new keymap is seen");
    let mut text = |code| labels.label(code, ansi);
    assert_eq!(text(KeyCode::Y).as_deref(), Some("z"));
    assert_eq!(text(KeyCode::Z).as_deref(), Some("y"));
    assert_eq!(text(KeyCode::SEMICOLON).as_deref(), Some("ö"));
}

/// The group switch of a desktop's layout switcher (Cinnamon, Xfce, KDE on X11 lock another XKB
/// group), against an X server: with a second group on the keys, locking it makes `changed()`
/// true and the labels the second layout's; locking the first brings the first back.
///
/// The second group is made through the core `ChangeKeyboardMapping` request (four keysyms a key:
/// the first two are group 1, the last two group 2; the server turns them into an XKB map with
/// two groups), because Debian's Xvfb here takes `setxkbmap` and `xkbcomp` and then goes back to
/// its US keymap (see the task report).
#[cfg(target_os = "linux")]
#[test]
fn xkb_group_switch_changes_labels() {
    let _turn = X_SERVER.lock().unwrap_or_else(|e| e.into_inner());
    use catav_desktop::keys::linux::XkbLabels;
    use std::time::{Duration, Instant};
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xkb::{self, ConnectionExt as _};
    use x11rb::protocol::xproto::{ConnectionExt as _, ModMask};

    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("skipped: needs an X server");
        return;
    }
    let ansi = PhysicalLayout::PcAnsi;
    let (conn, _) = x11rb::connect(None).unwrap();
    conn.xkb_use_extension(1, 0).unwrap().reply().unwrap();
    let map = |keycode: u8, syms: [u32; 4]| {
        conn.change_keyboard_mapping(1, keycode, 4, &syms)
            .unwrap()
            .check()
            .unwrap();
    };
    let lock = |group: u8| {
        conn.xkb_latch_lock_state(
            xkb::ID::USE_CORE_KBD.into(),
            ModMask::from(0u16),
            ModMask::from(0u16),
            true,
            xkb::Group::from(group),
            ModMask::from(0u16),
            false,
            0,
        )
        .unwrap()
        .check()
        .unwrap();
        conn.flush().unwrap();
    };
    // The server's own keymap is put back when the test ends, whatever happens.
    struct Restore<'a, F: Fn(u8, [u32; 4]), G: Fn(u8)>(&'a F, &'a G);
    impl<F: Fn(u8, [u32; 4]), G: Fn(u8)> Drop for Restore<'_, F, G> {
        fn drop(&mut self) {
            (self.1)(0);
            (self.0)(29, [0x79, 0x59, 0, 0]);
            (self.0)(52, [0x7a, 0x5a, 0, 0]);
            (self.0)(47, [0x3b, 0x3a, 0, 0]);
        }
    }
    let _restore = Restore(&map, &lock);
    // The keys at the US Y, Z and ; positions (evdev's codes plus 8): group 1 is US, group 2 is
    // German (Latin-1 keysyms are their code points).
    map(29, [0x79, 0x59, 0x7a, 0x5a]);
    map(52, [0x7a, 0x5a, 0x79, 0x59]);
    map(47, [0x3b, 0x3a, 0xf6, 0xd6]);
    lock(0);

    let mut labels = XkbLabels::new();
    assert_eq!(labels.label(KeyCode::Y, ansi).as_deref(), Some("y"));
    assert_eq!(labels.label(KeyCode::SEMICOLON, ansi).as_deref(), Some(";"));
    // The events of the setup above may still be on their way.
    std::thread::sleep(Duration::from_millis(300));
    let _ = labels.changed();
    assert!(!labels.changed(), "nothing more happened");

    let waits = |labels: &mut XkbLabels| {
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until {
            if labels.changed() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    };
    lock(1);
    assert!(waits(&mut labels), "the switch to group 2 is seen");
    assert_eq!(labels.label(KeyCode::Y, ansi).as_deref(), Some("z"));
    assert_eq!(labels.label(KeyCode::Z, ansi).as_deref(), Some("y"));
    assert_eq!(labels.label(KeyCode::SEMICOLON, ansi).as_deref(), Some("ö"));
    lock(0);
    assert!(waits(&mut labels), "the switch back to group 1 is seen");
    assert_eq!(labels.label(KeyCode::Y, ansi).as_deref(), Some("y"));
    assert_eq!(labels.label(KeyCode::SEMICOLON, ansi).as_deref(), Some(";"));
    assert!(!labels.changed(), "nothing more happened");
}
