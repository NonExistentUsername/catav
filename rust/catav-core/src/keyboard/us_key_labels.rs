//! `Keyboard/USKeyLabels.swift`: fallback keycap labels (US layout).

use super::key_code::KeyCode;
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub struct USKeyLabels;

impl USKeyLabels {
    pub fn labels() -> &'static BTreeMap<KeyCode, &'static str> {
        static LABELS: OnceLock<BTreeMap<KeyCode, &'static str>> = OnceLock::new();
        LABELS.get_or_init(|| {
            let pairs: &[(KeyCode, &'static str)] = &[
                (KeyCode::A, "A"),
                (KeyCode::S, "S"),
                (KeyCode::D, "D"),
                (KeyCode::F, "F"),
                (KeyCode::H, "H"),
                (KeyCode::G, "G"),
                (KeyCode::Z, "Z"),
                (KeyCode::X, "X"),
                (KeyCode::C, "C"),
                (KeyCode::V, "V"),
                (KeyCode::B, "B"),
                (KeyCode::Q, "Q"),
                (KeyCode::W, "W"),
                (KeyCode::E, "E"),
                (KeyCode::R, "R"),
                (KeyCode::Y, "Y"),
                (KeyCode::T, "T"),
                (KeyCode::ONE, "1"),
                (KeyCode::TWO, "2"),
                (KeyCode::THREE, "3"),
                (KeyCode::FOUR, "4"),
                (KeyCode::SIX, "6"),
                (KeyCode::FIVE, "5"),
                (KeyCode::EQUAL, "="),
                (KeyCode::NINE, "9"),
                (KeyCode::SEVEN, "7"),
                (KeyCode::MINUS, "-"),
                (KeyCode::EIGHT, "8"),
                (KeyCode::ZERO, "0"),
                (KeyCode::RIGHT_BRACKET, "]"),
                (KeyCode::O, "O"),
                (KeyCode::U, "U"),
                (KeyCode::LEFT_BRACKET, "["),
                (KeyCode::I, "I"),
                (KeyCode::P, "P"),
                (KeyCode::L, "L"),
                (KeyCode::J, "J"),
                (KeyCode::QUOTE, "'"),
                (KeyCode::K, "K"),
                (KeyCode::SEMICOLON, ";"),
                (KeyCode::BACKSLASH, "\\"),
                (KeyCode::COMMA, ","),
                (KeyCode::SLASH, "/"),
                (KeyCode::N, "N"),
                (KeyCode::M, "M"),
                (KeyCode::PERIOD, "."),
                (KeyCode::GRAVE, "`"),
                (KeyCode::ISO_SECTION, "§"),
                (KeyCode::JIS_YEN, "¥"),
                (KeyCode::JIS_UNDERSCORE, "_"),
            ];
            pairs.iter().copied().collect()
        })
    }
}
