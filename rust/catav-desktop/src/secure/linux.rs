//! Linux: password fields over AT-SPI, the desktop's accessibility bus (`atspi` on `zbus` 5).
//!
//! The watcher asks the session bus for the accessibility bus's address
//! (`org.a11y.Bus.GetAddress`), connects to it, and listens for one event, an object's focus
//! (`object:state-changed:focused`), registered with the registry so applications send it only
//! because someone listens. When an object takes the focus its role is asked
//! (`Accessible.GetRole`): `PASSWORD_TEXT` is a password field. It loses the focus when it says
//! so, when another object takes it, or when its application leaves the bus. Nothing else is
//! read: no name, text or state of any object, and nothing is kept but the field's bus name and
//! path while it has the focus.
//!
//! It never switches accessibility on for the session (`org.a11y.Status.IsEnabled`): GTK
//! applications report their fields anyway; Qt, Chromium and Firefox only while a screen reader
//! or the session's accessibility is on. Not detected: a GTK 4 plain `GtkEntry` with its text hidden
//! (its role stays a text box; `GtkPasswordEntry` is detected), Qt on native Wayland without a
//! screen reader, and terminal prompts (turning echo off is invisible to AT-SPI).
//! When the registry restarts (a new owner of its name) the event is registered with it again.
//! Without a session or accessibility bus, or once the bus closes, it says it can't tell and
//! tries again, soon at first, then less often ([`retry_after`]). The thread blocks on the bus
//! between events: no polling, no wake-ups.

use super::{Detection, FocusSource, Reporter};
use atspi::events::object::StateChangedEvent;
use atspi::proxy::accessible::AccessibleProxyBlocking;
use atspi::proxy::bus::BusProxyBlocking;
use atspi::proxy::registry::RegistryProxyBlocking;
use atspi::{Role, State};
use std::time::Duration;
use zbus::blocking::fdo::DBusProxy;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zbus::names::OwnedUniqueName;
use zbus::proxy::CacheProperties;
use zbus::zvariant::OwnedObjectPath;
use zbus::{MatchRule, Message};

/// How long the watcher waits before it first looks for the accessibility bus again, after
/// the bus closed or wasn't there.
pub const RETRY_FIRST: Duration = Duration::from_secs(2);

/// The longest it waits between looks.
pub const RETRY_MAX: Duration = Duration::from_secs(60);

/// The wait before the next look for the bus after `failures` looks in a row found none:
/// [`RETRY_FIRST`], doubled each time, at most [`RETRY_MAX`].
pub fn retry_after(failures: u32) -> Duration {
    RETRY_FIRST
        .saturating_mul(1u32 << failures.min(16))
        .min(RETRY_MAX)
}

/// The longest an application may take to say its object's role (a hung one mustn't stall the
/// watcher).
const CALL_TIMEOUT: Duration = Duration::from_secs(2);

/// How many messages may wait for the watcher.
const QUEUE: usize = 256;

/// The registry's name for the event the watcher listens to.
const FOCUS_EVENT: &str = "object:state-changed:focused";

/// The registry's well-known name on the accessibility bus.
const REGISTRY: &str = "org.a11y.atspi.Registry";

/// The bus's rules for what the watcher receives: objects' focus changes, and applications
/// leaving the bus.
const FOCUS_RULE: &str =
    "type='signal',interface='org.a11y.atspi.Event.Object',member='StateChanged',arg0='focused'";
const NAMES_RULE: &str = "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged'";

/// The AT-SPI focus watcher.
pub struct AtspiFocus;

impl AtspiFocus {
    pub fn new() -> AtspiFocus {
        AtspiFocus
    }
}

impl Default for AtspiFocus {
    fn default() -> AtspiFocus {
        AtspiFocus::new()
    }
}

impl FocusSource for AtspiFocus {
    fn watch(self, mut report: Reporter) {
        // Looks in a row that found no bus.
        let mut failures = 0;
        loop {
            let why = match connect() {
                Ok(watch) => {
                    if !report.detection(Detection::Watching) {
                        return;
                    }
                    failures = 0;
                    match follow(watch, &mut report) {
                        Some(why) => why,
                        None => return,
                    }
                }
                Err(why) => why,
            };
            if !report.unavailable(why) {
                return;
            }
            std::thread::sleep(retry_after(failures));
            failures = failures.saturating_add(1);
        }
    }
}

/// The accessibility bus's address, from the session bus; `None` without a session bus, or
/// without an accessibility bus on it.
pub fn a11y_address() -> Option<String> {
    let session = Connection::session().ok()?;
    let bus = BusProxyBlocking::builder(&session)
        .cache_properties(CacheProperties::No)
        .build()
        .ok()?;
    bus.get_address().ok()
}

/// A connection to the accessibility bus, the rules in place and the event registered.
struct Watch {
    bus: Connection,
    /// What the bus sends the watcher.
    events: MessageIterator,
    registry: RegistryProxyBlocking<'static>,
}

/// Connected to the accessibility bus, the rules in place and the event registered; else what's
/// missing.
fn connect() -> Result<Watch, &'static str> {
    let address = a11y_address().ok_or("no accessibility bus in this session")?;
    // The stream below takes every message the bus sends the watcher, replies too; room for a
    // burst of applications starting while it asks a role (a full queue holds up the replies
    // until the call's timeout).
    let bus = zbus::blocking::connection::Builder::address(address.as_str())
        .and_then(|b| b.method_timeout(CALL_TIMEOUT).max_queued(QUEUE).build())
        .map_err(|_| "the accessibility bus didn't let it connect")?;
    // The stream first, so nothing sent after the rules is missed.
    let events = MessageIterator::from(&bus);
    let dbus = DBusProxy::new(&bus).map_err(|_| "the accessibility bus didn't answer")?;
    for rule in [FOCUS_RULE, NAMES_RULE] {
        let rule = MatchRule::try_from(rule).map_err(|_| "a bad match rule")?;
        dbus.add_match_rule(rule)
            .map_err(|_| "the accessibility bus refused its rules")?;
    }
    let registry = RegistryProxyBlocking::builder(&bus)
        .cache_properties(CacheProperties::No)
        .build()
        .map_err(|_| "no accessibility registry")?;
    registry
        .register_event(FOCUS_EVENT)
        .map_err(|_| "the accessibility registry didn't answer")?;
    Ok(Watch {
        bus,
        events,
        registry,
    })
}

/// The object that has the focus, while it is a password field: its application's bus name and
/// its path.
type Field = (OwnedUniqueName, OwnedObjectPath);

/// Follows the focus until the loop is gone (`None`) or the bus or registry is (what happened).
fn follow(watch: Watch, report: &mut Reporter) -> Option<&'static str> {
    let Watch {
        bus,
        events,
        registry,
    } = watch;
    let mut field: Option<Field> = None;
    for message in events {
        let Ok(message) = message else {
            break;
        };
        if message.message_type() != Type::Signal {
            continue;
        }
        let focused = match seen(&message) {
            Seen::RegistryBack => {
                // A restarted registry knows no listener: register again, or start over.
                if registry.register_event(FOCUS_EVENT).is_err() {
                    break;
                }
                continue;
            }
            Seen::Focus { object, on: true } => {
                let password = is_password(&bus, &object);
                field = password.then_some(object);
                password
            }
            Seen::Focus { object, on: false } if field.as_ref() == Some(&object) => {
                field = None;
                false
            }
            Seen::Left(name) if field.as_ref().is_some_and(|(app, _)| *app == name) => {
                field = None;
                false
            }
            _ => continue,
        };
        if !report.focused(focused) {
            return None;
        }
    }
    Some("the accessibility bus closed")
}

/// What a message on the bus says.
enum Seen {
    /// An object took (`on`) or lost the focus.
    Focus {
        object: Field,
        on: bool,
    },
    /// An application left the bus.
    Left(OwnedUniqueName),
    /// The registry has a new owner (it restarted).
    RegistryBack,
    Other,
}

fn seen(message: &Message) -> Seen {
    let header = message.header();
    let member = header.member().map(|m| m.as_str());
    let interface = header.interface().map(|i| i.as_str());
    match (interface, member) {
        (Some("org.a11y.atspi.Event.Object"), Some("StateChanged")) => {
            let Ok(event) = StateChangedEvent::try_from(message) else {
                return Seen::Other;
            };
            if event.state != State::Focused {
                return Seen::Other;
            }
            let Some(name) = event.item.name() else {
                return Seen::Other;
            };
            let object = (
                OwnedUniqueName::from(name.to_owned()),
                OwnedObjectPath::from(event.item.path().to_owned()),
            );
            Seen::Focus {
                object,
                on: event.enabled,
            }
        }
        (Some("org.freedesktop.DBus"), Some("NameOwnerChanged")) => {
            match message.body().deserialize::<(String, String, String)>() {
                Ok((name, _, new_owner)) if name == REGISTRY && !new_owner.is_empty() => {
                    Seen::RegistryBack
                }
                Ok((name, _, new_owner)) if new_owner.is_empty() => {
                    match OwnedUniqueName::try_from(name) {
                        Ok(name) => Seen::Left(name),
                        Err(_) => Seen::Other,
                    }
                }
                _ => Seen::Other,
            }
        }
        _ => Seen::Other,
    }
}

/// Whether `object` is a password field (`PASSWORD_TEXT`). An application that doesn't answer
/// in time, or an object gone, is taken for not one.
fn is_password(bus: &Connection, (app, path): &Field) -> bool {
    let role = AccessibleProxyBlocking::builder(bus)
        .destination(app.as_ref())
        .and_then(|b| b.path(path.as_ref()))
        .map(|b| b.cache_properties(CacheProperties::No))
        .and_then(|b| b.build())
        .and_then(|object| object.get_role());
    matches!(role, Ok(Role::PasswordText))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use zbus::zvariant::Value;

    fn name_owner_changed(name: &str, old: &str, new: &str) -> Message {
        Message::signal(
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "NameOwnerChanged",
        )
        .unwrap()
        .sender("org.freedesktop.DBus")
        .unwrap()
        .build(&(name, old, new))
        .unwrap()
    }

    fn state_changed(state: &str, on: bool) -> Message {
        let props: HashMap<&str, Value> = HashMap::new();
        Message::signal(
            "/org/a11y/atspi/accessible/7",
            "org.a11y.atspi.Event.Object",
            "StateChanged",
        )
        .unwrap()
        .sender(":1.7")
        .unwrap()
        .build(&(state, i32::from(on), 0i32, Value::I32(0), props))
        .unwrap()
    }

    /// What the watcher reads in the bus's messages: an object's focus taken or lost (other
    /// states are nothing), an application leaving, and the registry restarting (its name
    /// getting a new owner; its leaving alone is nothing).
    #[test]
    fn messages_are_read_as_the_watcher_needs() {
        let field = (
            OwnedUniqueName::try_from(":1.7").unwrap(),
            OwnedObjectPath::try_from("/org/a11y/atspi/accessible/7").unwrap(),
        );
        assert!(matches!(
            seen(&state_changed("focused", true)),
            Seen::Focus { object, on: true } if object == field
        ));
        assert!(matches!(
            seen(&state_changed("focused", false)),
            Seen::Focus { object, on: false } if object == field
        ));
        assert!(matches!(seen(&state_changed("showing", true)), Seen::Other));
        assert!(matches!(
            seen(&name_owner_changed(":1.7", ":1.7", "")),
            Seen::Left(name) if name == field.0
        ));
        assert!(matches!(
            seen(&name_owner_changed(REGISTRY, "", ":1.9")),
            Seen::RegistryBack
        ));
        assert!(matches!(
            seen(&name_owner_changed(REGISTRY, ":1.2", ":1.9")),
            Seen::RegistryBack
        ));
        assert!(matches!(
            seen(&name_owner_changed(REGISTRY, ":1.2", "")),
            Seen::Other
        ));
        assert!(matches!(
            seen(&name_owner_changed(":1.8", "", ":1.8")),
            Seen::Other
        ));
    }

    /// After the bus closes, or when it isn't there, the watcher looks again soon, then less
    /// often: 2 s, doubling, at most a minute.
    #[test]
    fn retries_back_off_to_a_minute() {
        let waits: Vec<u64> = (0..8).map(|n| retry_after(n).as_secs()).collect();
        assert_eq!(waits, [2, 4, 8, 16, 32, 60, 60, 60]);
        assert_eq!(retry_after(u32::MAX), RETRY_MAX);
    }
}
