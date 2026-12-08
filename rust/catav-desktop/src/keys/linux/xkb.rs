//! The text of the keys: xkbcommon's state and keymap, and the layout's keycap labels.

use crate::keys::table::{self, evdev_codes};
use crate::keys::{LabelSource, Press, Translator};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
use x11rb::connection::Connection as _;
use x11rb::protocol::Event;
use x11rb::protocol::xkb::{
    ConnectionExt as _, EventType as XkbEventType, MapPart, SelectEventsAux,
};
use x11rb::xcb_ffi::XCBConnection;
use xkbcommon::xkb;

/// Linux's keys: evdev codes through the table, xkbcommon for the text.
pub struct XkbTranslator {
    /// The state and its keymap; none if xkbcommon has no keymap at all (its data missing):
    /// then keys type nothing and Caps Lock is kept by its key and the lights.
    xkb: Option<(xkb::State, xkb::Keymap)>,
    caps: bool,
    source: &'static str,
}

impl XkbTranslator {
    /// With the X server's keymap, or xkbcommon's defaults without one.
    pub fn new() -> XkbTranslator {
        XkbTranslator::from_x_server()
            .or_else(|| XkbTranslator::from_names("", ""))
            .unwrap_or(XkbTranslator {
                xkb: None,
                caps: false,
                source: "no keymap",
            })
    }

    /// With the layout and variant named (RMLVO, the default rules and model): `None` if
    /// xkbcommon can't make the keymap (no xkb-data).
    pub fn from_names(layout: &str, variant: &str) -> Option<XkbTranslator> {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keymap = xkb::Keymap::new_from_names(
            &context,
            "",
            "",
            layout,
            variant,
            None,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )?;
        Some(XkbTranslator {
            xkb: Some((xkb::State::new(&keymap), keymap)),
            caps: false,
            source: "xkbcommon's defaults",
        })
    }

    /// With the keymap and state of the X server's core keyboard (its connection closed
    /// after).
    fn from_x_server() -> Option<XkbTranslator> {
        let (conn, _) = x11rb::xcb_ffi::XCBConnection::connect(None).ok()?;
        let (mut major, mut minor, mut event, mut error) = (0, 0, 0, 0);
        let ok = xkb::x11::setup_xkb_extension(
            &conn,
            xkb::x11::MIN_MAJOR_XKB_VERSION,
            xkb::x11::MIN_MINOR_XKB_VERSION,
            xkb::x11::SetupXkbExtensionFlags::NoFlags,
            &mut major,
            &mut minor,
            &mut event,
            &mut error,
        );
        if !ok {
            return None;
        }
        let device = xkb::x11::get_core_keyboard_device_id(&conn);
        if device < 0 {
            return None;
        }
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keymap =
            xkb::x11::keymap_new_from_device(&context, &conn, device, xkb::KEYMAP_COMPILE_NO_FLAGS);
        if keymap.get_raw_ptr().is_null() {
            return None;
        }
        let state = xkb::x11::state_new_from_device(&keymap, &conn, device);
        if state.get_raw_ptr().is_null() {
            return None;
        }
        Some(XkbTranslator {
            xkb: Some((state, keymap)),
            caps: false,
            source: "the X server",
        })
    }

    /// Where the keymap came from, for the probe's log.
    pub fn source(&self) -> &'static str {
        self.source
    }

    /// Caps Lock and Num Lock as a keyboard's lights show them.
    pub fn set_locks(&mut self, caps: bool, num: bool) {
        self.caps = caps;
        let Some((state, keymap)) = &mut self.xkb else {
            return;
        };
        let mut locked = state.serialize_mods(xkb::STATE_MODS_LOCKED);
        for (name, on) in [(xkb::MOD_NAME_CAPS, caps), (xkb::MOD_NAME_NUM, num)] {
            let index = keymap.mod_get_index(name);
            if index >= 32 {
                continue;
            }
            if on {
                locked |= 1 << index;
            } else {
                locked &= !(1 << index);
            }
        }
        let (depressed, latched) = (
            state.serialize_mods(xkb::STATE_MODS_DEPRESSED),
            state.serialize_mods(xkb::STATE_MODS_LATCHED),
        );
        let layouts = (
            state.serialize_layout(xkb::STATE_LAYOUT_DEPRESSED),
            state.serialize_layout(xkb::STATE_LAYOUT_LATCHED),
            state.serialize_layout(xkb::STATE_LAYOUT_LOCKED),
        );
        state.update_mask(depressed, latched, locked, layouts.0, layouts.1, layouts.2);
    }
}

impl Default for XkbTranslator {
    fn default() -> XkbTranslator {
        XkbTranslator::new()
    }
}

impl Translator for XkbTranslator {
    type Key = u16;

    fn code(&self, key: u16, layout: PhysicalLayout) -> Option<KeyCode> {
        table::from_evdev(key, layout)
    }

    fn is_iso_key(&self, key: u16) -> bool {
        key == evdev_codes::KEY_102ND
    }

    fn translate(&mut self, key: u16, press: Press, _held: &[KeyCode], text: bool) -> String {
        let Some((state, _)) = &mut self.xkb else {
            if key == evdev_codes::KEY_CAPSLOCK && press == Press::Down {
                self.caps = !self.caps;
            }
            return String::new();
        };
        let keycode = xkb::Keycode::new(u32::from(key) + 8);
        // The text before the key changes the state (xkbcommon's convention). Alt+key is a
        // shortcut, not text (AltGr is a level of its own, not Alt). Without `text` (the
        // password gate shut) the state is fed and no text is made.
        let text = match press {
            Press::Up => String::new(),
            _ if !text => String::new(),
            _ if state.mod_name_is_active(xkb::MOD_NAME_ALT, xkb::STATE_MODS_EFFECTIVE) => {
                String::new()
            }
            _ => state.key_get_utf8(keycode),
        };
        match press {
            Press::Down => {
                state.update_key(keycode, xkb::KeyDirection::Down);
            }
            Press::Up => {
                state.update_key(keycode, xkb::KeyDirection::Up);
            }
            Press::Repeat => {}
        }
        text
    }

    fn caps_lock(&self) -> bool {
        match &self.xkb {
            Some((state, _)) => {
                state.mod_name_is_active(xkb::MOD_NAME_CAPS, xkb::STATE_MODS_LOCKED)
            }
            None => self.caps,
        }
    }
}

/// The keycap labels in the layout active now: what each key types at its first level, in
/// the X server's current group (GNOME's and KDE's layout switchers set it; under XWayland
/// the server's keymap is XWayland's). A state of its own, never the reader's, with no
/// modifier and no lock but the group: it uses no key the person pressed.
///
/// The server tells (XKB events, on a connection kept open and read on the slow tick, no
/// thread) when the group, the keyboard or its map changes.
pub struct XkbLabels {
    x: Option<XConnection>,
    keymap: Option<xkb::Keymap>,
    /// At level 0 of the active group.
    state: Option<xkb::State>,
    /// The server's effective group, as the last event or keymap said.
    group: u8,
    /// The keymap or group changed since the labels' state was made.
    stale: bool,
}

/// The X connection the XKB events come on.
struct XConnection {
    conn: XCBConnection,
    device: i32,
}

impl XkbLabels {
    /// Follows the X server's keyboard, or xkbcommon's defaults (US) when there is no X
    /// server; those never change.
    pub fn new() -> XkbLabels {
        let x = XkbLabels::connect();
        let mut labels = XkbLabels {
            x,
            keymap: None,
            state: None,
            group: 0,
            stale: true,
        };
        labels.rebuild();
        labels
    }

    fn connect() -> Option<XConnection> {
        let (conn, _) = XCBConnection::connect(None).ok()?;
        let (mut major, mut minor, mut event, mut error) = (0, 0, 0, 0);
        let ok = xkb::x11::setup_xkb_extension(
            &conn,
            xkb::x11::MIN_MAJOR_XKB_VERSION,
            xkb::x11::MIN_MINOR_XKB_VERSION,
            xkb::x11::SetupXkbExtensionFlags::NoFlags,
            &mut major,
            &mut minor,
            &mut event,
            &mut error,
        );
        let device = xkb::x11::get_core_keyboard_device_id(&conn);
        if !ok || device < 0 {
            return None;
        }
        // The state's, the keyboard's and the map's changes, all of them (the server's
        // detail filter for the group alone isn't one Docker can try): `changed` below
        // reads only the group of a state event, and only on the slow tick.
        let maps = MapPart::KEY_TYPES
            | MapPart::KEY_SYMS
            | MapPart::MODIFIER_MAP
            | MapPart::EXPLICIT_COMPONENTS
            | MapPart::KEY_ACTIONS
            | MapPart::KEY_BEHAVIORS
            | MapPart::VIRTUAL_MODS
            | MapPart::VIRTUAL_MOD_MAP;
        conn.xkb_select_events(
            x11rb::protocol::xkb::ID::USE_CORE_KBD.into(),
            XkbEventType::from(0u16),
            XkbEventType::NEW_KEYBOARD_NOTIFY
                | XkbEventType::MAP_NOTIFY
                | XkbEventType::STATE_NOTIFY,
            maps,
            maps,
            &SelectEventsAux::default(),
        )
        .ok()?;
        conn.flush().ok()?;
        Some(XConnection { conn, device })
    }

    /// The keymap and group as the server has them now (or xkbcommon's defaults).
    fn rebuild(&mut self) {
        self.stale = false;
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let mut group = 0;
        let keymap = match &self.x {
            Some(x) => {
                let keymap = xkb::x11::keymap_new_from_device(
                    &context,
                    &x.conn,
                    x.device,
                    xkb::KEYMAP_COMPILE_NO_FLAGS,
                );
                if keymap.get_raw_ptr().is_null() {
                    None
                } else {
                    let live = xkb::x11::state_new_from_device(&keymap, &x.conn, x.device);
                    if !live.get_raw_ptr().is_null() {
                        group = live.serialize_layout(xkb::STATE_LAYOUT_EFFECTIVE);
                    }
                    Some(keymap)
                }
            }
            None => None,
        }
        .or_else(|| {
            xkb::Keymap::new_from_names(
                &context,
                "",
                "",
                "",
                "",
                None,
                xkb::KEYMAP_COMPILE_NO_FLAGS,
            )
        });
        self.state = keymap.as_ref().map(|keymap| {
            let mut state = xkb::State::new(keymap);
            // No modifier and no lock (not Caps Lock, not Num Lock): only the group.
            state.update_mask(0, 0, 0, 0, 0, group);
            state
        });
        self.group = u8::try_from(group).unwrap_or(0);
        self.keymap = keymap;
    }
}

impl Default for XkbLabels {
    fn default() -> XkbLabels {
        XkbLabels::new()
    }
}

impl LabelSource for XkbLabels {
    fn label(&mut self, code: KeyCode, layout: PhysicalLayout) -> Option<String> {
        if self.stale {
            self.rebuild();
        }
        let key = table::to_evdev(code, layout)?;
        let text = self
            .state
            .as_ref()?
            .key_get_utf8(xkb::Keycode::new(u32::from(key) + 8));
        // Nothing (a dead key, a key with no symbol) is no label.
        (!text.is_empty()).then_some(text)
    }

    fn changed(&mut self) -> bool {
        let Some(x) = &self.x else {
            return false;
        };
        let mut changed = false;
        // Every event waiting; the connection is read here, on the slow tick, and nowhere
        // else.
        while let Ok(Some(event)) = x.conn.poll_for_event() {
            match event {
                Event::XkbStateNotify(e) => {
                    // Only the group is read (its keys, mods and keycode are not).
                    if e.group != self.group.into() {
                        self.group = e.group.into();
                        changed = true;
                    }
                }
                Event::XkbNewKeyboardNotify(_) | Event::XkbMapNotify(_) => changed = true,
                _ => {}
            }
        }
        self.stale |= changed;
        changed
    }
}
