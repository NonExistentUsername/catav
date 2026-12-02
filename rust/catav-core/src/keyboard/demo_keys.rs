//! `DemoKeys` from `View/CatView.swift`: maps characters to US key codes for demo typing.

use super::key_code::KeyCode;
use super::us_key_labels::USKeyLabels;
use std::collections::HashMap;
use std::sync::OnceLock;

pub struct DemoKeys;

impl DemoKeys {
    pub fn code(ch: char) -> Option<KeyCode> {
        let s: String = ch.to_lowercase().collect();
        Self::map().get(&s).copied()
    }

    fn map() -> &'static HashMap<String, KeyCode> {
        static MAP: OnceLock<HashMap<String, KeyCode>> = OnceLock::new();
        MAP.get_or_init(|| {
            let mut m: HashMap<String, KeyCode> = HashMap::new();
            m.insert(" ".to_string(), KeyCode::SPACE);
            m.insert("\n".to_string(), KeyCode::RETURN);
            for (code, label) in USKeyLabels::labels() {
                m.insert(label.to_lowercase(), *code);
            }
            m
        })
    }
}
