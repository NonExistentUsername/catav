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
//! or the session's accessibility is on (`docs/superpowers/notes/2026-12-04-password-fields.md`).
//! Without a session or accessibility bus it says it can't tell, and tries again every
//! [`RETRY`]. The thread blocks on the bus between events: no polling, no wake-ups.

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

/// How long the watcher waits before it looks for the accessibility bus again.
pub const RETRY: Duration = Duration::from_secs(60);

/// The longest an application may take to say its object's role (a hung one mustn't stall the
/// watcher).
const CALL_TIMEOUT: Duration = Duration::from_secs(2);

/// How many messages may wait for the watcher.
const QUEUE: usize = 256;

/// The registry's name for the event the watcher listens to.
const FOCUS_EVENT: &str = "object:state-changed:focused";

/// The bus's rules for what the watcher receives: objects' focus changes, and applications
/// leaving the bus.
const FOCUS_RULE: &str =
    "type='signal',interface='org.a11y.atspi.Event.Object',member='StateChanged',arg0='focused'";
const NAMES_RULE: &str = "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged'";

/// The AT-SPI focus watcher.
pub struct AtspiFocus {
    retry: Duration,
}

impl AtspiFocus {
    pub fn new() -> AtspiFocus {
        AtspiFocus { retry: RETRY }
    }
}

impl Default for AtspiFocus {
    fn default() -> AtspiFocus {
        AtspiFocus::new()
    }
}

impl FocusSource for AtspiFocus {
    fn watch(self, mut report: Reporter) {
        loop {
            let why = match connect() {
                Ok((bus, events)) => {
                    if !report.detection(Detection::Watching) {
                        return;
                    }
                    match follow(&bus, events, &mut report) {
                        Some(why) => why,
                        None => return,
                    }
                }
                Err(why) => why,
            };
            if !report.unavailable(why) {
                return;
            }
            std::thread::sleep(self.retry);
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

/// Connected to the accessibility bus, the rules in place and the event registered: the bus and
/// what it sends the watcher. Else what's missing.
fn connect() -> Result<(Connection, MessageIterator), &'static str> {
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
    Ok((bus, events))
}

/// The object that has the focus, while it is a password field: its application's bus name and
/// its path.
type Field = (OwnedUniqueName, OwnedObjectPath);

/// Follows the focus until the loop is gone (`None`) or the bus is (what happened).
fn follow(
    bus: &Connection,
    events: MessageIterator,
    report: &mut Reporter,
) -> Option<&'static str> {
    let mut field: Option<Field> = None;
    for message in events {
        let Ok(message) = message else {
            break;
        };
        if message.message_type() != Type::Signal {
            continue;
        }
        let focused = match seen(&message) {
            Seen::Focus { object, on: true } => {
                let password = is_password(bus, &object);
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
