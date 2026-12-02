//! Virtual key codes (`Keyboard/KeyCode.swift`). Values equal Carbon's `kVK_*` constants.

/// A macOS virtual key code (the physical key, independent of the input source).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct KeyCode(pub u16);

impl KeyCode {
    pub const A: KeyCode = KeyCode(0x00);
    pub const S: KeyCode = KeyCode(0x01);
    pub const D: KeyCode = KeyCode(0x02);
    pub const F: KeyCode = KeyCode(0x03);
    pub const H: KeyCode = KeyCode(0x04);
    pub const G: KeyCode = KeyCode(0x05);
    pub const Z: KeyCode = KeyCode(0x06);
    pub const X: KeyCode = KeyCode(0x07);
    pub const C: KeyCode = KeyCode(0x08);
    pub const V: KeyCode = KeyCode(0x09);
    pub const ISO_SECTION: KeyCode = KeyCode(0x0A);
    pub const B: KeyCode = KeyCode(0x0B);
    pub const Q: KeyCode = KeyCode(0x0C);
    pub const W: KeyCode = KeyCode(0x0D);
    pub const E: KeyCode = KeyCode(0x0E);
    pub const R: KeyCode = KeyCode(0x0F);
    pub const Y: KeyCode = KeyCode(0x10);
    pub const T: KeyCode = KeyCode(0x11);
    pub const ONE: KeyCode = KeyCode(0x12);
    pub const TWO: KeyCode = KeyCode(0x13);
    pub const THREE: KeyCode = KeyCode(0x14);
    pub const FOUR: KeyCode = KeyCode(0x15);
    pub const SIX: KeyCode = KeyCode(0x16);
    pub const FIVE: KeyCode = KeyCode(0x17);
    pub const EQUAL: KeyCode = KeyCode(0x18);
    pub const NINE: KeyCode = KeyCode(0x19);
    pub const SEVEN: KeyCode = KeyCode(0x1A);
    pub const MINUS: KeyCode = KeyCode(0x1B);
    pub const EIGHT: KeyCode = KeyCode(0x1C);
    pub const ZERO: KeyCode = KeyCode(0x1D);
    pub const RIGHT_BRACKET: KeyCode = KeyCode(0x1E);
    pub const O: KeyCode = KeyCode(0x1F);
    pub const U: KeyCode = KeyCode(0x20);
    pub const LEFT_BRACKET: KeyCode = KeyCode(0x21);
    pub const I: KeyCode = KeyCode(0x22);
    pub const P: KeyCode = KeyCode(0x23);
    pub const RETURN: KeyCode = KeyCode(0x24);
    pub const L: KeyCode = KeyCode(0x25);
    pub const J: KeyCode = KeyCode(0x26);
    pub const QUOTE: KeyCode = KeyCode(0x27);
    pub const K: KeyCode = KeyCode(0x28);
    pub const SEMICOLON: KeyCode = KeyCode(0x29);
    pub const BACKSLASH: KeyCode = KeyCode(0x2A);
    pub const COMMA: KeyCode = KeyCode(0x2B);
    pub const SLASH: KeyCode = KeyCode(0x2C);
    pub const N: KeyCode = KeyCode(0x2D);
    pub const M: KeyCode = KeyCode(0x2E);
    pub const PERIOD: KeyCode = KeyCode(0x2F);
    pub const TAB: KeyCode = KeyCode(0x30);
    pub const SPACE: KeyCode = KeyCode(0x31);
    pub const GRAVE: KeyCode = KeyCode(0x32);
    pub const DELETE: KeyCode = KeyCode(0x33);
    pub const ESCAPE: KeyCode = KeyCode(0x35);
    pub const RIGHT_COMMAND: KeyCode = KeyCode(0x36);
    pub const COMMAND: KeyCode = KeyCode(0x37);
    pub const LEFT_SHIFT: KeyCode = KeyCode(0x38);
    pub const CAPS_LOCK: KeyCode = KeyCode(0x39);
    pub const OPTION: KeyCode = KeyCode(0x3A);
    pub const CONTROL: KeyCode = KeyCode(0x3B);
    pub const RIGHT_SHIFT: KeyCode = KeyCode(0x3C);
    pub const RIGHT_OPTION: KeyCode = KeyCode(0x3D);
    pub const RIGHT_CONTROL: KeyCode = KeyCode(0x3E);
    pub const FUNCTION: KeyCode = KeyCode(0x3F);
    pub const F1: KeyCode = KeyCode(0x7A);
    pub const F2: KeyCode = KeyCode(0x78);
    pub const F3: KeyCode = KeyCode(0x63);
    pub const F4: KeyCode = KeyCode(0x76);
    pub const F5: KeyCode = KeyCode(0x60);
    pub const F6: KeyCode = KeyCode(0x61);
    pub const F7: KeyCode = KeyCode(0x62);
    pub const F8: KeyCode = KeyCode(0x64);
    pub const F9: KeyCode = KeyCode(0x65);
    pub const F10: KeyCode = KeyCode(0x6D);
    pub const F11: KeyCode = KeyCode(0x67);
    pub const F12: KeyCode = KeyCode(0x6F);
    pub const F13: KeyCode = KeyCode(0x69);
    pub const F14: KeyCode = KeyCode(0x6B);
    pub const F15: KeyCode = KeyCode(0x71);
    pub const F16: KeyCode = KeyCode(0x6A);
    pub const F17: KeyCode = KeyCode(0x40);
    pub const F18: KeyCode = KeyCode(0x4F);
    pub const F19: KeyCode = KeyCode(0x50);
    pub const HELP: KeyCode = KeyCode(0x72);
    pub const HOME: KeyCode = KeyCode(0x73);
    pub const PAGE_UP: KeyCode = KeyCode(0x74);
    pub const FORWARD_DELETE: KeyCode = KeyCode(0x75);
    pub const END: KeyCode = KeyCode(0x77);
    pub const PAGE_DOWN: KeyCode = KeyCode(0x79);
    pub const LEFT_ARROW: KeyCode = KeyCode(0x7B);
    pub const RIGHT_ARROW: KeyCode = KeyCode(0x7C);
    pub const DOWN_ARROW: KeyCode = KeyCode(0x7D);
    pub const UP_ARROW: KeyCode = KeyCode(0x7E);
    pub const JIS_YEN: KeyCode = KeyCode(0x5D);
    pub const JIS_UNDERSCORE: KeyCode = KeyCode(0x5E);
    pub const JIS_KEYPAD_COMMA: KeyCode = KeyCode(0x5F);
    pub const JIS_EISU: KeyCode = KeyCode(0x66);
    pub const JIS_KANA: KeyCode = KeyCode(0x68);
    pub const KEYPAD0: KeyCode = KeyCode(0x52);
    pub const KEYPAD1: KeyCode = KeyCode(0x53);
    pub const KEYPAD2: KeyCode = KeyCode(0x54);
    pub const KEYPAD3: KeyCode = KeyCode(0x55);
    pub const KEYPAD4: KeyCode = KeyCode(0x56);
    pub const KEYPAD5: KeyCode = KeyCode(0x57);
    pub const KEYPAD6: KeyCode = KeyCode(0x58);
    pub const KEYPAD7: KeyCode = KeyCode(0x59);
    pub const KEYPAD8: KeyCode = KeyCode(0x5B);
    pub const KEYPAD9: KeyCode = KeyCode(0x5C);
    pub const KEYPAD_ENTER: KeyCode = KeyCode(0x4C);
    pub const KEYPAD_DECIMAL: KeyCode = KeyCode(0x41);
    pub const KEYPAD_MINUS: KeyCode = KeyCode(0x4E);
    pub const KEYPAD_EQUALS: KeyCode = KeyCode(0x51);
}
/// Which hand side of the keyboard a key belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ModifierKind {
    Shift,
    Control,
    Option,
    Command,
    Function,
    CapsLock,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyRole {
    /// Produces text (letters, digits, punctuation), labelled from the active input source.
    Character,
    Space,
    Modifier(ModifierKind, Side),
    /// Tab, Return, Delete, arrows, JIS mode keys: labelled with a fixed symbol.
    Special,
}
