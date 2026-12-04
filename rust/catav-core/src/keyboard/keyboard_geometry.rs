//! `Keyboard/KeyboardGeometry.swift`.

use super::key_code::{KeyCode, KeyRole, ModifierKind, Side};
use crate::geom::{Rect, Size};
use std::collections::HashMap;

/// One key on the cat's keyboard. `rect` is in key units (u), origin top-left, y down,
/// covering the key's full pitch (renderers inset it for gaps).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct KeyCap {
    pub code: KeyCode,
    pub rect: Rect,
    pub role: KeyRole,
    /// Fixed glyph for non-character keys. `None` for character keys and space.
    pub symbol: Option<&'static str>,
}

/// The keyboard's shape: a MacBook's ANSI, ISO or JIS, or a PC's ANSI or ISO (phase 4, appended so
/// the FFI's layout bytes 0–2 keep their meaning). JIS is the Mac's only.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PhysicalLayout {
    Ansi,
    Iso,
    Jis,
    PcAnsi,
    PcIso,
}

impl PhysicalLayout {
    /// A PC keyboard (Windows and Linux): its keys named in words, Ctrl, Win and Alt along the
    /// bottom, and no fn key.
    pub fn is_pc(self) -> bool {
        matches!(self, PhysicalLayout::PcAnsi | PhysicalLayout::PcIso)
    }
}

/// A MacBook-style keyboard without the function row, plus a thin strip on top that
/// stands in for Escape and the F-keys. A PC's keeps the MacBook's rows and widths, so the cat
/// sits at it the same way; the Mac's key codes name its keys (the shells map their own to them).
#[derive(Clone, Debug)]
pub struct KeyboardGeometry {
    pub layout: PhysicalLayout,
    pub keys: Vec<KeyCap>,
    pub size: Size,
    pub strip_rect: Rect,
    index: HashMap<KeyCode, usize>,
}

struct Spec {
    code: KeyCode,
    width: f64,
    role: KeyRole,
    symbol: Option<&'static str>,
}

impl KeyboardGeometry {
    pub const ROW_ORIGIN: f64 = 0.45;
    pub const ROW_PITCH: f64 = 1.0;
    pub const WIDTH: f64 = 14.5;

    pub(crate) fn new(layout: PhysicalLayout, keys: Vec<KeyCap>) -> KeyboardGeometry {
        let size = Size::new(Self::WIDTH, Self::ROW_ORIGIN + 5.0 * Self::ROW_PITCH);
        let strip_rect = Rect::new(0.0, 0.0, Self::WIDTH, 0.35);
        let mut index: HashMap<KeyCode, usize> = HashMap::new();
        for (i, key) in keys.iter().enumerate() {
            index.insert(key.code, i);
        }
        KeyboardGeometry {
            layout,
            keys,
            size,
            strip_rect,
            index,
        }
    }

    /// The cap for a key code, resolving keys this layout lacks to their nearest MacBook
    /// equivalent (forward delete to delete, keypad digits to the number row, ...). `None` if unmapped.
    pub fn cap(&self, code: KeyCode) -> Option<KeyCap> {
        if let Some(&i) = self.index.get(&code) {
            return Some(self.keys[i]);
        }
        let alias = Self::alias(code)?;
        self.index.get(&alias).map(|&i| self.keys[i])
    }

    /// The slot in the top strip for Escape and F1-F19 (F13+ share the last slot).
    pub fn strip_target(&self, code: KeyCode) -> Option<Rect> {
        let slot = STRIP_SLOTS.iter().find(|(c, _)| *c == code)?.1;
        let w = self.strip_rect.width() / 13.0;
        Some(Rect::new(
            slot as f64 * w,
            self.strip_rect.min_y(),
            w,
            self.strip_rect.height(),
        ))
    }

    pub fn make(layout: PhysicalLayout) -> KeyboardGeometry {
        match layout {
            PhysicalLayout::Ansi => {
                KeyboardGeometry::new(layout, ansi_keys(&Symbols::MAC, mac_bottom_row()))
            }
            PhysicalLayout::Iso => {
                KeyboardGeometry::new(layout, iso_keys(&Symbols::MAC, mac_bottom_row()))
            }
            PhysicalLayout::Jis => KeyboardGeometry::new(layout, jis_keys()),
            PhysicalLayout::PcAnsi => {
                KeyboardGeometry::new(layout, ansi_keys(&Symbols::PC, pc_bottom_row("Alt")))
            }
            PhysicalLayout::PcIso => {
                KeyboardGeometry::new(layout, iso_keys(&Symbols::PC, pc_bottom_row("AltGr")))
            }
        }
    }

    fn alias(code: KeyCode) -> Option<KeyCode> {
        ALIASES.iter().find(|(c, _)| *c == code).map(|(_, a)| *a)
    }
}

// MARK: - Layout tables

/// What the non-character keys show: the Mac's glyphs, or a PC's words.
struct Symbols {
    delete: &'static str,
    tab: &'static str,
    caps_lock: &'static str,
    ret: &'static str,
    shift: &'static str,
}

impl Symbols {
    const MAC: Symbols = Symbols {
        delete: "⌫",
        tab: "⇥",
        caps_lock: "⇪",
        ret: "⏎",
        shift: "⇧",
    };
    const PC: Symbols = Symbols {
        delete: "Bksp",
        tab: "Tab",
        caps_lock: "Caps",
        ret: "Enter",
        shift: "Shift",
    };
}

fn ch(code: KeyCode) -> Spec {
    Spec {
        code,
        width: 1.0,
        role: KeyRole::Character,
        symbol: None,
    }
}

fn sp(code: KeyCode, w: f64, s: &'static str) -> Spec {
    Spec {
        code,
        width: w,
        role: KeyRole::Special,
        symbol: Some(s),
    }
}

fn md(code: KeyCode, w: f64, k: ModifierKind, side: Side, s: &'static str) -> Spec {
    Spec {
        code,
        width: w,
        role: KeyRole::Modifier(k, side),
        symbol: Some(s),
    }
}

fn space(w: f64) -> Spec {
    Spec {
        code: KeyCode::SPACE,
        width: w,
        role: KeyRole::Space,
        symbol: None,
    }
}

fn row(r: i64, specs: Vec<Spec>) -> Vec<KeyCap> {
    let mut x = 0.0;
    let y = KeyboardGeometry::ROW_ORIGIN + r as f64 * KeyboardGeometry::ROW_PITCH;
    specs
        .into_iter()
        .map(|spec| {
            let cap = KeyCap {
                code: spec.code,
                rect: Rect::new(x, y, spec.width, KeyboardGeometry::ROW_PITCH),
                role: spec.role,
                symbol: spec.symbol,
            };
            x += spec.width;
            cap
        })
        .collect()
}

const DIGITS: [KeyCode; 10] = [
    KeyCode::ONE,
    KeyCode::TWO,
    KeyCode::THREE,
    KeyCode::FOUR,
    KeyCode::FIVE,
    KeyCode::SIX,
    KeyCode::SEVEN,
    KeyCode::EIGHT,
    KeyCode::NINE,
    KeyCode::ZERO,
];
const Q_ROW: [KeyCode; 10] = [
    KeyCode::Q,
    KeyCode::W,
    KeyCode::E,
    KeyCode::R,
    KeyCode::T,
    KeyCode::Y,
    KeyCode::U,
    KeyCode::I,
    KeyCode::O,
    KeyCode::P,
];
const A_ROW: [KeyCode; 9] = [
    KeyCode::A,
    KeyCode::S,
    KeyCode::D,
    KeyCode::F,
    KeyCode::G,
    KeyCode::H,
    KeyCode::J,
    KeyCode::K,
    KeyCode::L,
];
const Z_ROW: [KeyCode; 10] = [
    KeyCode::Z,
    KeyCode::X,
    KeyCode::C,
    KeyCode::V,
    KeyCode::B,
    KeyCode::N,
    KeyCode::M,
    KeyCode::COMMA,
    KeyCode::PERIOD,
    KeyCode::SLASH,
];

fn chs(codes: &[KeyCode]) -> Vec<Spec> {
    codes.iter().map(|c| ch(*c)).collect()
}

/// Concatenates specs: `[first...] + middle + [last...]`.
fn specs(parts: Vec<Vec<Spec>>) -> Vec<Spec> {
    parts.into_iter().flatten().collect()
}

/// Bottom row arrows: left and right full height, up and down stacked half-height in the middle column.
fn arrows(start_x: f64) -> Vec<KeyCap> {
    let y = KeyboardGeometry::ROW_ORIGIN + 4.0 * KeyboardGeometry::ROW_PITCH;
    let cap = |code, rect, symbol| KeyCap {
        code,
        rect,
        role: KeyRole::Special,
        symbol: Some(symbol),
    };
    vec![
        cap(KeyCode::LEFT_ARROW, Rect::new(start_x, y, 1.0, 1.0), "←"),
        cap(
            KeyCode::UP_ARROW,
            Rect::new(start_x + 1.0, y, 1.0, 0.5),
            "↑",
        ),
        cap(
            KeyCode::DOWN_ARROW,
            Rect::new(start_x + 1.0, y + 0.5, 1.0, 0.5),
            "↓",
        ),
        cap(
            KeyCode::RIGHT_ARROW,
            Rect::new(start_x + 2.0, y, 1.0, 1.0),
            "→",
        ),
    ]
}

fn mac_bottom_row() -> Vec<KeyCap> {
    let mut keys = row(
        4,
        vec![
            md(
                KeyCode::FUNCTION,
                1.0,
                ModifierKind::Function,
                Side::Left,
                "fn",
            ),
            md(
                KeyCode::CONTROL,
                1.0,
                ModifierKind::Control,
                Side::Left,
                "⌃",
            ),
            md(KeyCode::OPTION, 1.0, ModifierKind::Option, Side::Left, "⌥"),
            md(
                KeyCode::COMMAND,
                1.25,
                ModifierKind::Command,
                Side::Left,
                "⌘",
            ),
            space(5.0),
            md(
                KeyCode::RIGHT_COMMAND,
                1.25,
                ModifierKind::Command,
                Side::Right,
                "⌘",
            ),
            md(
                KeyCode::RIGHT_OPTION,
                1.0,
                ModifierKind::Option,
                Side::Right,
                "⌥",
            ),
        ],
    );
    keys.extend(arrows(11.5));
    keys
}

/// A PC's bottom row: Ctrl, Win, Alt, space, Alt (AltGr on ISO), Ctrl, then the arrows as on a
/// MacBook. No fn key (a PC's keyboard hooks can't see it); the right Win and Menu keys don't fit
/// the MacBook's width and are left out.
fn pc_bottom_row(right_alt: &'static str) -> Vec<KeyCap> {
    let mut keys = row(
        4,
        vec![
            md(
                KeyCode::CONTROL,
                1.25,
                ModifierKind::Control,
                Side::Left,
                "Ctrl",
            ),
            md(
                KeyCode::COMMAND,
                1.25,
                ModifierKind::Command,
                Side::Left,
                "Win",
            ),
            md(
                KeyCode::OPTION,
                1.25,
                ModifierKind::Option,
                Side::Left,
                "Alt",
            ),
            space(5.25),
            md(
                KeyCode::RIGHT_OPTION,
                1.25,
                ModifierKind::Option,
                Side::Right,
                right_alt,
            ),
            md(
                KeyCode::RIGHT_CONTROL,
                1.25,
                ModifierKind::Control,
                Side::Right,
                "Ctrl",
            ),
        ],
    );
    keys.extend(arrows(11.5));
    keys
}

fn ansi_keys(s: &Symbols, bottom_row: Vec<KeyCap>) -> Vec<KeyCap> {
    let mut keys = row(
        0,
        specs(vec![
            vec![ch(KeyCode::GRAVE)],
            chs(&DIGITS),
            vec![
                ch(KeyCode::MINUS),
                ch(KeyCode::EQUAL),
                sp(KeyCode::DELETE, 1.5, s.delete),
            ],
        ]),
    );
    keys.extend(row(
        1,
        specs(vec![
            vec![sp(KeyCode::TAB, 1.5, s.tab)],
            chs(&Q_ROW),
            vec![
                ch(KeyCode::LEFT_BRACKET),
                ch(KeyCode::RIGHT_BRACKET),
                ch(KeyCode::BACKSLASH),
            ],
        ]),
    ));
    keys.extend(row(
        2,
        specs(vec![
            vec![md(
                KeyCode::CAPS_LOCK,
                1.75,
                ModifierKind::CapsLock,
                Side::Left,
                s.caps_lock,
            )],
            chs(&A_ROW),
            vec![
                ch(KeyCode::SEMICOLON),
                ch(KeyCode::QUOTE),
                sp(KeyCode::RETURN, 1.75, s.ret),
            ],
        ]),
    ));
    keys.extend(row(
        3,
        specs(vec![
            vec![md(
                KeyCode::LEFT_SHIFT,
                2.25,
                ModifierKind::Shift,
                Side::Left,
                s.shift,
            )],
            chs(&Z_ROW),
            vec![md(
                KeyCode::RIGHT_SHIFT,
                2.25,
                ModifierKind::Shift,
                Side::Right,
                s.shift,
            )],
        ]),
    ));
    keys.extend(bottom_row);
    keys
}

/// Tall Return occupying the right column of rows 1-2 (the ISO/JIS "L" simplified to a rectangle).
fn tall_return(symbol: &'static str) -> KeyCap {
    KeyCap {
        code: KeyCode::RETURN,
        rect: Rect::new(
            13.5,
            KeyboardGeometry::ROW_ORIGIN + KeyboardGeometry::ROW_PITCH,
            1.0,
            2.0 * KeyboardGeometry::ROW_PITCH,
        ),
        role: KeyRole::Special,
        symbol: Some(symbol),
    }
}

fn iso_keys(s: &Symbols, bottom_row: Vec<KeyCap>) -> Vec<KeyCap> {
    let mut keys = row(
        0,
        specs(vec![
            vec![ch(KeyCode::ISO_SECTION)],
            chs(&DIGITS),
            vec![
                ch(KeyCode::MINUS),
                ch(KeyCode::EQUAL),
                sp(KeyCode::DELETE, 1.5, s.delete),
            ],
        ]),
    );
    keys.extend(row(
        1,
        specs(vec![
            vec![sp(KeyCode::TAB, 1.5, s.tab)],
            chs(&Q_ROW),
            vec![ch(KeyCode::LEFT_BRACKET), ch(KeyCode::RIGHT_BRACKET)],
        ]),
    ));
    keys.extend(row(
        2,
        specs(vec![
            vec![md(
                KeyCode::CAPS_LOCK,
                1.5,
                ModifierKind::CapsLock,
                Side::Left,
                s.caps_lock,
            )],
            chs(&A_ROW),
            vec![
                ch(KeyCode::SEMICOLON),
                ch(KeyCode::QUOTE),
                ch(KeyCode::BACKSLASH),
            ],
        ]),
    ));
    keys.push(tall_return(s.ret));
    keys.extend(row(
        3,
        specs(vec![
            vec![
                md(
                    KeyCode::LEFT_SHIFT,
                    1.25,
                    ModifierKind::Shift,
                    Side::Left,
                    s.shift,
                ),
                ch(KeyCode::GRAVE),
            ],
            chs(&Z_ROW),
            vec![md(
                KeyCode::RIGHT_SHIFT,
                2.25,
                ModifierKind::Shift,
                Side::Right,
                s.shift,
            )],
        ]),
    ));
    keys.extend(bottom_row);
    keys
}

fn jis_keys() -> Vec<KeyCap> {
    let mut keys = row(
        0,
        specs(vec![
            chs(&DIGITS),
            vec![
                ch(KeyCode::MINUS),
                ch(KeyCode::EQUAL),
                ch(KeyCode::JIS_YEN),
                sp(KeyCode::DELETE, 1.5, "⌫"),
            ],
        ]),
    );
    keys.extend(row(
        1,
        specs(vec![
            vec![sp(KeyCode::TAB, 1.5, "⇥")],
            chs(&Q_ROW),
            vec![ch(KeyCode::LEFT_BRACKET), ch(KeyCode::RIGHT_BRACKET)],
        ]),
    ));
    keys.extend(row(
        2,
        specs(vec![
            vec![md(
                KeyCode::CONTROL,
                1.5,
                ModifierKind::Control,
                Side::Left,
                "⌃",
            )],
            chs(&A_ROW),
            vec![
                ch(KeyCode::SEMICOLON),
                ch(KeyCode::QUOTE),
                ch(KeyCode::BACKSLASH),
            ],
        ]),
    ));
    keys.push(tall_return(Symbols::MAC.ret));
    keys.extend(row(
        3,
        specs(vec![
            vec![md(
                KeyCode::LEFT_SHIFT,
                2.25,
                ModifierKind::Shift,
                Side::Left,
                "⇧",
            )],
            chs(&Z_ROW),
            vec![
                ch(KeyCode::JIS_UNDERSCORE),
                md(
                    KeyCode::RIGHT_SHIFT,
                    1.25,
                    ModifierKind::Shift,
                    Side::Right,
                    "⇧",
                ),
            ],
        ]),
    ));
    keys.extend(row(
        4,
        vec![
            md(
                KeyCode::FUNCTION,
                1.0,
                ModifierKind::Function,
                Side::Left,
                "fn",
            ),
            md(
                KeyCode::CAPS_LOCK,
                1.0,
                ModifierKind::CapsLock,
                Side::Left,
                "⇪",
            ),
            md(KeyCode::OPTION, 1.0, ModifierKind::Option, Side::Left, "⌥"),
            md(
                KeyCode::COMMAND,
                1.25,
                ModifierKind::Command,
                Side::Left,
                "⌘",
            ),
            sp(KeyCode::JIS_EISU, 1.25, "英数"),
            space(3.5),
            sp(KeyCode::JIS_KANA, 1.25, "かな"),
            md(
                KeyCode::RIGHT_COMMAND,
                1.25,
                ModifierKind::Command,
                Side::Right,
                "⌘",
            ),
        ],
    ));
    keys.extend(arrows(11.5));
    keys
}

/// Keys a MacBook lacks, mapped to the key a MacBook user would press instead; and the right Win
/// key, which a PC's drawing leaves out, to the left one.
const ALIASES: &[(KeyCode, KeyCode)] = &[
    (KeyCode::FORWARD_DELETE, KeyCode::DELETE),
    (KeyCode::RIGHT_CONTROL, KeyCode::CONTROL),
    (KeyCode::RIGHT_OPTION, KeyCode::OPTION),
    (KeyCode::HOME, KeyCode::LEFT_ARROW),
    (KeyCode::END, KeyCode::RIGHT_ARROW),
    (KeyCode::PAGE_UP, KeyCode::UP_ARROW),
    (KeyCode::PAGE_DOWN, KeyCode::DOWN_ARROW),
    (KeyCode::KEYPAD0, KeyCode::ZERO),
    (KeyCode::KEYPAD1, KeyCode::ONE),
    (KeyCode::KEYPAD2, KeyCode::TWO),
    (KeyCode::KEYPAD3, KeyCode::THREE),
    (KeyCode::KEYPAD4, KeyCode::FOUR),
    (KeyCode::KEYPAD5, KeyCode::FIVE),
    (KeyCode::KEYPAD6, KeyCode::SIX),
    (KeyCode::KEYPAD7, KeyCode::SEVEN),
    (KeyCode::KEYPAD8, KeyCode::EIGHT),
    (KeyCode::KEYPAD9, KeyCode::NINE),
    (KeyCode::KEYPAD_ENTER, KeyCode::RETURN),
    (KeyCode::KEYPAD_DECIMAL, KeyCode::PERIOD),
    (KeyCode::KEYPAD_MINUS, KeyCode::MINUS),
    (KeyCode::KEYPAD_EQUALS, KeyCode::EQUAL),
    (KeyCode(0x43), KeyCode::EIGHT),
    (KeyCode(0x45), KeyCode::EQUAL),
    (KeyCode(0x4B), KeyCode::SLASH), // keypad * + /
    (KeyCode::JIS_KEYPAD_COMMA, KeyCode::COMMA),
    (KeyCode::ISO_SECTION, KeyCode::GRAVE),
    (KeyCode::GRAVE, KeyCode::ISO_SECTION),
    (KeyCode::JIS_YEN, KeyCode::BACKSLASH),
    (KeyCode::JIS_UNDERSCORE, KeyCode::SLASH),
    (KeyCode::JIS_EISU, KeyCode::COMMAND),
    (KeyCode::JIS_KANA, KeyCode::RIGHT_COMMAND),
    (KeyCode::FUNCTION, KeyCode::CONTROL),
    (KeyCode::RIGHT_COMMAND, KeyCode::COMMAND),
];

const STRIP_SLOTS: &[(KeyCode, i64)] = &[
    (KeyCode::ESCAPE, 0),
    (KeyCode::F1, 1),
    (KeyCode::F2, 2),
    (KeyCode::F3, 3),
    (KeyCode::F4, 4),
    (KeyCode::F5, 5),
    (KeyCode::F6, 6),
    (KeyCode::F7, 7),
    (KeyCode::F8, 8),
    (KeyCode::F9, 9),
    (KeyCode::F10, 10),
    (KeyCode::F11, 11),
    (KeyCode::F12, 12),
    (KeyCode::F13, 12),
    (KeyCode::F14, 12),
    (KeyCode::F15, 12),
    (KeyCode::F16, 12),
    (KeyCode::F17, 12),
    (KeyCode::F18, 12),
    (KeyCode::F19, 12),
];
