//! Keycap labels for the person's keyboard layout (`MacShell/Input/LayoutLabels.swift`
//! `labels(for:geometry:)`): the policy, given each shell's way of asking the OS what a key types
//! (Carbon's `UCKeyTranslate` on the Mac, `ToUnicodeEx` on Windows, xkbcommon on Linux).

use catav_core::keyboard::key_code::{KeyCode, KeyRole};
use catav_core::keyboard::keyboard_geometry::KeyboardGeometry;
use catav_core::keyboard::us_key_labels::USKeyLabels;
use std::collections::BTreeMap;

/// A label for every key of `geometry`, for `Renderer::set_labels`: a character key shows what
/// `translate` says it types ([`keycap_label`]), or its US label if that is nothing or a control
/// character; the space bar is blank; every other key shows its fixed symbol.
pub fn labels_for(
    geometry: &KeyboardGeometry,
    mut translate: impl FnMut(KeyCode) -> Option<String>,
) -> BTreeMap<KeyCode, String> {
    let mut out = BTreeMap::new();
    for cap in &geometry.keys {
        match cap.role {
            KeyRole::Character => {
                if let Some(label) = translate(cap.code).as_deref().and_then(keycap_label) {
                    out.insert(cap.code, label);
                } else if let Some(fallback) = USKeyLabels::labels().get(&cap.code) {
                    out.insert(cap.code, (*fallback).to_string());
                }
            }
            KeyRole::Space => {
                out.insert(cap.code, String::new());
            }
            _ => {
                if let Some(symbol) = cap.symbol {
                    out.insert(cap.code, symbol.to_string());
                }
            }
        }
    }
    out
}

/// The keycap text for what a key types, as `translate` keeps it: `None` for nothing or text
/// that starts with a control character (below U+0020, or DEL); one character uppercased like a
/// real keycap (Unicode's full mapping, as Swift's `uppercased()`: "ß" is "SS"); longer text as
/// it is.
pub fn keycap_label(text: &str) -> Option<String> {
    let first = u32::from(text.chars().next()?);
    if first < 0x20 || first == 0x7F {
        return None;
    }
    Some(if graphemes(text).len() == 1 {
        text.to_uppercase()
    } else {
        text.to_string()
    })
}

/// `text` split as Swift splits a `String` into `Character`s (extended grapheme clusters), for
/// what the shells meet: CR LF, combining marks (U+0300–036F, U+1AB0–1AFF, U+1DC0–1DFF,
/// U+20D0–20FF, U+FE20–FE2F), variation selectors, emoji skin tones, tags, ZWJ sequences and
/// flag pairs. Other scripts' marks count as characters of their own (no demo key and no
/// one-letter keycap has them).
pub(crate) fn graphemes(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        let mut end = start + c.len_utf8();
        let mut joined = false;
        let mut flag = is_regional_indicator(c);
        // A control character stands alone, but for CR LF.
        let control = c.is_control();
        while let Some(&(i, next)) = chars.peek() {
            let takes = if control {
                c == '\r' && next == '\n' && end == start + 1
            } else {
                extends(next) || joined || (flag && is_regional_indicator(next))
            };
            if !takes {
                break;
            }
            joined = next == '\u{200D}';
            flag = false;
            end = i + next.len_utf8();
            chars.next();
        }
        out.push(&text[start..end]);
    }
    out
}

/// A scalar that joins the character before it.
fn extends(c: char) -> bool {
    matches!(u32::from(c),
        0x0300..=0x036F
        | 0x1AB0..=0x1AFF
        | 0x1DC0..=0x1DFF
        | 0x20D0..=0x20FF
        | 0xFE00..=0xFE0F
        | 0xFE20..=0xFE2F
        | 0x200D
        | 0x1F3FB..=0x1F3FF
        | 0xE0020..=0xE007F
        | 0xE0100..=0xE01EF)
}

fn is_regional_indicator(c: char) -> bool {
    (0x1F1E6..=0x1F1FF).contains(&u32::from(c))
}

#[cfg(test)]
mod tests {
    use super::graphemes;

    #[test]
    fn graphemes_join_what_swift_joins() {
        assert_eq!(graphemes("ab"), ["a", "b"]);
        assert_eq!(graphemes("a\r\nb"), ["a", "\r\n", "b"]);
        assert_eq!(graphemes("\r\r\n"), ["\r", "\r\n"]);
        assert_eq!(graphemes("\r\n\u{301}"), ["\r\n", "\u{301}"]);
        assert_eq!(graphemes("e\u{301}x"), ["e\u{301}", "x"]);
        assert_eq!(graphemes("🐈‍⬛!"), ["🐈‍⬛", "!"]);
        assert_eq!(graphemes("👍🏽"), ["👍🏽"]);
        assert_eq!(graphemes("🇺🇦🇳🇱"), ["🇺🇦", "🇳🇱"]);
        assert_eq!(graphemes("Й€"), ["Й", "€"]);
        assert!(graphemes("").is_empty());
    }
}
