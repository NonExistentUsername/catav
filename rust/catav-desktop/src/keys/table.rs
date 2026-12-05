//! The OS's physical keys → the core's key codes. The core names physical keys by the Mac's
//! virtual key codes (Carbon `kVK_*`, `catav_core::keyboard::key_code`); a PC names them by
//! scan code: Windows by the XT set-1 scan code and the E0 ("extended") prefix, which tells the
//! arrows, the navigation keys, the right Ctrl and Alt, the Win keys and the keypad's Enter and
//! / from the keys that share their codes; Linux by evdev's `KEY_*` codes, which for the main
//! block (1–88) are the set-1 codes themselves (the kernel's `atkbd` table is laid out so) and
//! past it have codes of their own. One table holds both columns.
//!
//! Keys are mapped by where they are, never by what they type (a layout's virtual keys move
//! with the layout; the paw goes to the key that was pressed). One key depends on the
//! keyboard's shape: the top-left key (set-1 0x29, `KEY_GRAVE`) is `GRAVE` on an ANSI keyboard
//! but `ISO_SECTION` on an ISO one, whose `GRAVE` is the 102nd key left of Z (0x56,
//! `KEY_102ND`), as on the Mac's ISO keyboards (`KeyboardGeometry::iso_keys`).
//!
//! Mapped: the main block, F1–F19 (the strip on top of the cat's keyboard), the arrows and
//! navigation keys, the keypad, the Win keys (the core's ⌘), and JIS's ¥ and ろ keys (ABNT2's
//! extra / too), which the cat's keyboard shows as \ and /. Not mapped (no paw): Insert, Print
//! Screen, Scroll Lock, Pause, Num Lock, Menu, F20–F24, media and power keys.

use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;

/// The set-1 scan code of the ISO keyboard's 102nd key, left of Z (no E0): its first press
/// says the keyboard is ISO.
pub const ISO_SCANCODE: u16 = 0x56;

/// evdev's key codes (`linux/input-event-codes.h`), those the table and the readers use.
pub mod evdev_codes {
    pub const KEY_ESC: u16 = 1;
    pub const KEY_1: u16 = 2;
    pub const KEY_2: u16 = 3;
    pub const KEY_3: u16 = 4;
    pub const KEY_4: u16 = 5;
    pub const KEY_5: u16 = 6;
    pub const KEY_6: u16 = 7;
    pub const KEY_7: u16 = 8;
    pub const KEY_8: u16 = 9;
    pub const KEY_9: u16 = 10;
    pub const KEY_0: u16 = 11;
    pub const KEY_MINUS: u16 = 12;
    pub const KEY_EQUAL: u16 = 13;
    pub const KEY_BACKSPACE: u16 = 14;
    pub const KEY_TAB: u16 = 15;
    pub const KEY_Q: u16 = 16;
    pub const KEY_W: u16 = 17;
    pub const KEY_E: u16 = 18;
    pub const KEY_R: u16 = 19;
    pub const KEY_T: u16 = 20;
    pub const KEY_Y: u16 = 21;
    pub const KEY_U: u16 = 22;
    pub const KEY_I: u16 = 23;
    pub const KEY_O: u16 = 24;
    pub const KEY_P: u16 = 25;
    pub const KEY_LEFTBRACE: u16 = 26;
    pub const KEY_RIGHTBRACE: u16 = 27;
    pub const KEY_ENTER: u16 = 28;
    pub const KEY_LEFTCTRL: u16 = 29;
    pub const KEY_A: u16 = 30;
    pub const KEY_S: u16 = 31;
    pub const KEY_D: u16 = 32;
    pub const KEY_F: u16 = 33;
    pub const KEY_G: u16 = 34;
    pub const KEY_H: u16 = 35;
    pub const KEY_J: u16 = 36;
    pub const KEY_K: u16 = 37;
    pub const KEY_L: u16 = 38;
    pub const KEY_SEMICOLON: u16 = 39;
    pub const KEY_APOSTROPHE: u16 = 40;
    pub const KEY_GRAVE: u16 = 41;
    pub const KEY_LEFTSHIFT: u16 = 42;
    pub const KEY_BACKSLASH: u16 = 43;
    pub const KEY_Z: u16 = 44;
    pub const KEY_X: u16 = 45;
    pub const KEY_C: u16 = 46;
    pub const KEY_V: u16 = 47;
    pub const KEY_B: u16 = 48;
    pub const KEY_N: u16 = 49;
    pub const KEY_M: u16 = 50;
    pub const KEY_COMMA: u16 = 51;
    pub const KEY_DOT: u16 = 52;
    pub const KEY_SLASH: u16 = 53;
    pub const KEY_RIGHTSHIFT: u16 = 54;
    pub const KEY_KPASTERISK: u16 = 55;
    pub const KEY_LEFTALT: u16 = 56;
    pub const KEY_SPACE: u16 = 57;
    pub const KEY_CAPSLOCK: u16 = 58;
    pub const KEY_F1: u16 = 59;
    pub const KEY_F2: u16 = 60;
    pub const KEY_F3: u16 = 61;
    pub const KEY_F4: u16 = 62;
    pub const KEY_F5: u16 = 63;
    pub const KEY_F6: u16 = 64;
    pub const KEY_F7: u16 = 65;
    pub const KEY_F8: u16 = 66;
    pub const KEY_F9: u16 = 67;
    pub const KEY_F10: u16 = 68;
    pub const KEY_NUMLOCK: u16 = 69;
    pub const KEY_SCROLLLOCK: u16 = 70;
    pub const KEY_KP7: u16 = 71;
    pub const KEY_KP8: u16 = 72;
    pub const KEY_KP9: u16 = 73;
    pub const KEY_KPMINUS: u16 = 74;
    pub const KEY_KP4: u16 = 75;
    pub const KEY_KP5: u16 = 76;
    pub const KEY_KP6: u16 = 77;
    pub const KEY_KPPLUS: u16 = 78;
    pub const KEY_KP1: u16 = 79;
    pub const KEY_KP2: u16 = 80;
    pub const KEY_KP3: u16 = 81;
    pub const KEY_KP0: u16 = 82;
    pub const KEY_KPDOT: u16 = 83;
    pub const KEY_102ND: u16 = 86;
    pub const KEY_F11: u16 = 87;
    pub const KEY_F12: u16 = 88;
    pub const KEY_RO: u16 = 89;
    pub const KEY_KPENTER: u16 = 96;
    pub const KEY_RIGHTCTRL: u16 = 97;
    pub const KEY_KPSLASH: u16 = 98;
    pub const KEY_SYSRQ: u16 = 99;
    pub const KEY_RIGHTALT: u16 = 100;
    pub const KEY_HOME: u16 = 102;
    pub const KEY_UP: u16 = 103;
    pub const KEY_PAGEUP: u16 = 104;
    pub const KEY_LEFT: u16 = 105;
    pub const KEY_RIGHT: u16 = 106;
    pub const KEY_END: u16 = 107;
    pub const KEY_DOWN: u16 = 108;
    pub const KEY_PAGEDOWN: u16 = 109;
    pub const KEY_INSERT: u16 = 110;
    pub const KEY_DELETE: u16 = 111;
    pub const KEY_POWER: u16 = 116;
    pub const KEY_KPEQUAL: u16 = 117;
    pub const KEY_PAUSE: u16 = 119;
    pub const KEY_YEN: u16 = 124;
    pub const KEY_LEFTMETA: u16 = 125;
    pub const KEY_RIGHTMETA: u16 = 126;
    pub const KEY_COMPOSE: u16 = 127;
    pub const KEY_F13: u16 = 183;
    pub const KEY_F14: u16 = 184;
    pub const KEY_F15: u16 = 185;
    pub const KEY_F16: u16 = 186;
    pub const KEY_F17: u16 = 187;
    pub const KEY_F18: u16 = 188;
    pub const KEY_F19: u16 = 189;
}

use evdev_codes as ev;

/// The cat's key for a physical key: fixed, or the top-left key, whose code depends on the
/// keyboard's shape.
#[derive(Clone, Copy)]
enum Cat {
    Key(KeyCode),
    TopLeft,
}

/// One physical key: its set-1 scan code, whether it has the E0 prefix, its evdev code, and
/// the cat's key.
struct Row {
    scancode: u16,
    extended: bool,
    evdev: u16,
    cat: Cat,
}

const fn key(scancode: u16, evdev: u16, code: KeyCode) -> Row {
    Row {
        scancode,
        extended: false,
        evdev,
        cat: Cat::Key(code),
    }
}

const fn e0(scancode: u16, evdev: u16, code: KeyCode) -> Row {
    Row {
        scancode,
        extended: true,
        evdev,
        cat: Cat::Key(code),
    }
}

/// The keypad's ×, + and ÷ (`kVK_ANSI_Keypad*`, which the core doesn't name; its geometry shows
/// them on 8, = and /).
const KEYPAD_MULTIPLY: KeyCode = KeyCode(0x43);
const KEYPAD_PLUS: KeyCode = KeyCode(0x45);
const KEYPAD_DIVIDE: KeyCode = KeyCode(0x4B);

const ROWS: &[Row] = &[
    // The main block: set-1 scan code = evdev code.
    key(0x01, ev::KEY_ESC, KeyCode::ESCAPE),
    key(0x02, ev::KEY_1, KeyCode::ONE),
    key(0x03, ev::KEY_2, KeyCode::TWO),
    key(0x04, ev::KEY_3, KeyCode::THREE),
    key(0x05, ev::KEY_4, KeyCode::FOUR),
    key(0x06, ev::KEY_5, KeyCode::FIVE),
    key(0x07, ev::KEY_6, KeyCode::SIX),
    key(0x08, ev::KEY_7, KeyCode::SEVEN),
    key(0x09, ev::KEY_8, KeyCode::EIGHT),
    key(0x0A, ev::KEY_9, KeyCode::NINE),
    key(0x0B, ev::KEY_0, KeyCode::ZERO),
    key(0x0C, ev::KEY_MINUS, KeyCode::MINUS),
    key(0x0D, ev::KEY_EQUAL, KeyCode::EQUAL),
    key(0x0E, ev::KEY_BACKSPACE, KeyCode::DELETE),
    key(0x0F, ev::KEY_TAB, KeyCode::TAB),
    key(0x10, ev::KEY_Q, KeyCode::Q),
    key(0x11, ev::KEY_W, KeyCode::W),
    key(0x12, ev::KEY_E, KeyCode::E),
    key(0x13, ev::KEY_R, KeyCode::R),
    key(0x14, ev::KEY_T, KeyCode::T),
    key(0x15, ev::KEY_Y, KeyCode::Y),
    key(0x16, ev::KEY_U, KeyCode::U),
    key(0x17, ev::KEY_I, KeyCode::I),
    key(0x18, ev::KEY_O, KeyCode::O),
    key(0x19, ev::KEY_P, KeyCode::P),
    key(0x1A, ev::KEY_LEFTBRACE, KeyCode::LEFT_BRACKET),
    key(0x1B, ev::KEY_RIGHTBRACE, KeyCode::RIGHT_BRACKET),
    key(0x1C, ev::KEY_ENTER, KeyCode::RETURN),
    key(0x1D, ev::KEY_LEFTCTRL, KeyCode::CONTROL),
    key(0x1E, ev::KEY_A, KeyCode::A),
    key(0x1F, ev::KEY_S, KeyCode::S),
    key(0x20, ev::KEY_D, KeyCode::D),
    key(0x21, ev::KEY_F, KeyCode::F),
    key(0x22, ev::KEY_G, KeyCode::G),
    key(0x23, ev::KEY_H, KeyCode::H),
    key(0x24, ev::KEY_J, KeyCode::J),
    key(0x25, ev::KEY_K, KeyCode::K),
    key(0x26, ev::KEY_L, KeyCode::L),
    key(0x27, ev::KEY_SEMICOLON, KeyCode::SEMICOLON),
    key(0x28, ev::KEY_APOSTROPHE, KeyCode::QUOTE),
    Row {
        scancode: 0x29,
        extended: false,
        evdev: ev::KEY_GRAVE,
        cat: Cat::TopLeft,
    },
    key(0x2A, ev::KEY_LEFTSHIFT, KeyCode::LEFT_SHIFT),
    // ANSI's \ above Return; ISO's # left of Return (the Mac's ISO keyboards name it the same).
    key(0x2B, ev::KEY_BACKSLASH, KeyCode::BACKSLASH),
    key(0x2C, ev::KEY_Z, KeyCode::Z),
    key(0x2D, ev::KEY_X, KeyCode::X),
    key(0x2E, ev::KEY_C, KeyCode::C),
    key(0x2F, ev::KEY_V, KeyCode::V),
    key(0x30, ev::KEY_B, KeyCode::B),
    key(0x31, ev::KEY_N, KeyCode::N),
    key(0x32, ev::KEY_M, KeyCode::M),
    key(0x33, ev::KEY_COMMA, KeyCode::COMMA),
    key(0x34, ev::KEY_DOT, KeyCode::PERIOD),
    key(0x35, ev::KEY_SLASH, KeyCode::SLASH),
    key(0x36, ev::KEY_RIGHTSHIFT, KeyCode::RIGHT_SHIFT),
    key(0x37, ev::KEY_KPASTERISK, KEYPAD_MULTIPLY),
    key(0x38, ev::KEY_LEFTALT, KeyCode::OPTION),
    key(0x39, ev::KEY_SPACE, KeyCode::SPACE),
    key(0x3A, ev::KEY_CAPSLOCK, KeyCode::CAPS_LOCK),
    key(0x3B, ev::KEY_F1, KeyCode::F1),
    key(0x3C, ev::KEY_F2, KeyCode::F2),
    key(0x3D, ev::KEY_F3, KeyCode::F3),
    key(0x3E, ev::KEY_F4, KeyCode::F4),
    key(0x3F, ev::KEY_F5, KeyCode::F5),
    key(0x40, ev::KEY_F6, KeyCode::F6),
    key(0x41, ev::KEY_F7, KeyCode::F7),
    key(0x42, ev::KEY_F8, KeyCode::F8),
    key(0x43, ev::KEY_F9, KeyCode::F9),
    key(0x44, ev::KEY_F10, KeyCode::F10),
    // 0x45 Num Lock (also Pause's second byte) and 0x46 Scroll Lock: not mapped.
    key(0x47, ev::KEY_KP7, KeyCode::KEYPAD7),
    key(0x48, ev::KEY_KP8, KeyCode::KEYPAD8),
    key(0x49, ev::KEY_KP9, KeyCode::KEYPAD9),
    key(0x4A, ev::KEY_KPMINUS, KeyCode::KEYPAD_MINUS),
    key(0x4B, ev::KEY_KP4, KeyCode::KEYPAD4),
    key(0x4C, ev::KEY_KP5, KeyCode::KEYPAD5),
    key(0x4D, ev::KEY_KP6, KeyCode::KEYPAD6),
    key(0x4E, ev::KEY_KPPLUS, KEYPAD_PLUS),
    key(0x4F, ev::KEY_KP1, KeyCode::KEYPAD1),
    key(0x50, ev::KEY_KP2, KeyCode::KEYPAD2),
    key(0x51, ev::KEY_KP3, KeyCode::KEYPAD3),
    key(0x52, ev::KEY_KP0, KeyCode::KEYPAD0),
    key(0x53, ev::KEY_KPDOT, KeyCode::KEYPAD_DECIMAL),
    // The ISO keyboard's 102nd key, left of Z.
    key(ISO_SCANCODE, ev::KEY_102ND, KeyCode::GRAVE),
    key(0x57, ev::KEY_F11, KeyCode::F11),
    key(0x58, ev::KEY_F12, KeyCode::F12),
    // Past the main block, the codes differ.
    key(0x59, ev::KEY_KPEQUAL, KeyCode::KEYPAD_EQUALS),
    key(0x64, ev::KEY_F13, KeyCode::F13),
    key(0x65, ev::KEY_F14, KeyCode::F14),
    key(0x66, ev::KEY_F15, KeyCode::F15),
    key(0x67, ev::KEY_F16, KeyCode::F16),
    key(0x68, ev::KEY_F17, KeyCode::F17),
    key(0x69, ev::KEY_F18, KeyCode::F18),
    key(0x6A, ev::KEY_F19, KeyCode::F19),
    // JIS's ろ (ABNT2's /?) and ¥, shown as / and \.
    key(0x73, ev::KEY_RO, KeyCode::JIS_UNDERSCORE),
    key(0x7D, ev::KEY_YEN, KeyCode::JIS_YEN),
    // E0: the keys that share a main-block or keypad code.
    e0(0x1C, ev::KEY_KPENTER, KeyCode::KEYPAD_ENTER),
    e0(0x1D, ev::KEY_RIGHTCTRL, KeyCode::RIGHT_CONTROL),
    e0(0x35, ev::KEY_KPSLASH, KEYPAD_DIVIDE),
    e0(0x38, ev::KEY_RIGHTALT, KeyCode::RIGHT_OPTION),
    e0(0x47, ev::KEY_HOME, KeyCode::HOME),
    e0(0x48, ev::KEY_UP, KeyCode::UP_ARROW),
    e0(0x49, ev::KEY_PAGEUP, KeyCode::PAGE_UP),
    e0(0x4B, ev::KEY_LEFT, KeyCode::LEFT_ARROW),
    e0(0x4D, ev::KEY_RIGHT, KeyCode::RIGHT_ARROW),
    e0(0x4F, ev::KEY_END, KeyCode::END),
    e0(0x50, ev::KEY_DOWN, KeyCode::DOWN_ARROW),
    e0(0x51, ev::KEY_PAGEDOWN, KeyCode::PAGE_DOWN),
    e0(0x53, ev::KEY_DELETE, KeyCode::FORWARD_DELETE),
    e0(0x5B, ev::KEY_LEFTMETA, KeyCode::COMMAND),
    e0(0x5C, ev::KEY_RIGHTMETA, KeyCode::RIGHT_COMMAND),
    // E0 52 Insert, E0 37 Print Screen, E0 5D Menu, E0 46 Break: not mapped.
];

fn resolve(cat: Cat, layout: PhysicalLayout) -> KeyCode {
    match (cat, layout) {
        (Cat::Key(code), _) => code,
        (Cat::TopLeft, PhysicalLayout::Iso | PhysicalLayout::PcIso) => KeyCode::ISO_SECTION,
        (Cat::TopLeft, _) => KeyCode::GRAVE,
    }
}

/// The cat's key for the Windows key with set-1 scan code `scancode` (Raw Input's `MakeCode`)
/// and the E0 prefix if `extended`, on a keyboard of `layout`; `None` for a key the cat's
/// keyboard hasn't got.
pub fn from_scancode(scancode: u16, extended: bool, layout: PhysicalLayout) -> Option<KeyCode> {
    ROWS.iter()
        .find(|r| r.scancode == scancode && r.extended == extended)
        .map(|r| resolve(r.cat, layout))
}

/// The cat's key for the evdev key `code` (`KEY_*`) on a keyboard of `layout`; `None` for a key
/// the cat's keyboard hasn't got.
pub fn from_evdev(code: u16, layout: PhysicalLayout) -> Option<KeyCode> {
    ROWS.iter()
        .find(|r| r.evdev == code)
        .map(|r| resolve(r.cat, layout))
}

/// The Windows key (set-1 scan code, E0 prefix) the cat's key `code` is on a keyboard of
/// `layout`: the inverse of [`from_scancode`], to ask the OS what the key types (keycap labels).
pub fn to_scancode(code: KeyCode, layout: PhysicalLayout) -> Option<(u16, bool)> {
    row_of(code, layout).map(|r| (r.scancode, r.extended))
}

/// The evdev key code the cat's key `code` is on a keyboard of `layout`: the inverse of
/// [`from_evdev`].
pub fn to_evdev(code: KeyCode, layout: PhysicalLayout) -> Option<u16> {
    row_of(code, layout).map(|r| r.evdev)
}

/// The first row whose key is `code` on `layout` (on ANSI the top-left key is the grave, ahead of
/// the 102nd key, which ANSI keyboards haven't got).
fn row_of(code: KeyCode, layout: PhysicalLayout) -> Option<&'static Row> {
    ROWS.iter().find(|r| resolve(r.cat, layout) == code)
}
