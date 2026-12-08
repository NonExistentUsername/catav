//! The system's light or dark setting.

use winit::event_loop::ActiveEventLoop;

/// Light or dark, as the system says: Windows' app mode; on Linux the XDG desktop portal's
/// `org.freedesktop.appearance` `color-scheme` (1 prefers dark), asked when a window opens;
/// light when it doesn't say.
pub fn system_theme(event_loop: &ActiveEventLoop) -> egui::Theme {
    #[cfg(windows)]
    let dark = event_loop.system_theme() == Some(winit::window::Theme::Dark);
    #[cfg(target_os = "linux")]
    let dark = {
        let _ = event_loop;
        portal::color_scheme() == Some(1)
    };
    if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    }
}

#[cfg(target_os = "linux")]
mod portal {
    use std::time::Duration;
    use zbus::zvariant::{OwnedValue, Value};

    const DESKTOP: &str = "org.freedesktop.portal.Desktop";
    /// The longest the portal may take to answer (the loop, and the cat, wait for it).
    const CALL_TIMEOUT: Duration = Duration::from_millis(300);

    /// The portal's `color-scheme`: 0 no preference, 1 dark, 2 light. `None` without a session
    /// bus or a running portal (it isn't started for this: Settings would wait for it), or if
    /// it doesn't say.
    pub fn color_scheme() -> Option<u32> {
        let bus = zbus::blocking::connection::Builder::session()
            .and_then(|b| b.method_timeout(CALL_TIMEOUT).build())
            .ok()?;
        let dbus = zbus::blocking::fdo::DBusProxy::new(&bus).ok()?;
        let name = zbus::names::BusName::try_from(DESKTOP).ok()?;
        if !dbus.name_has_owner(name).ok()? {
            return None;
        }
        let read = |method: &str| {
            let reply = bus
                .call_method(
                    Some(DESKTOP),
                    "/org/freedesktop/portal/desktop",
                    Some("org.freedesktop.portal.Settings"),
                    method,
                    &("org.freedesktop.appearance", "color-scheme"),
                )
                .ok()?;
            let value: OwnedValue = reply.body().deserialize().ok()?;
            scheme(&value)
        };
        // `ReadOne` (portal version 2); older portals have only `Read`, its answer wrapped once
        // more.
        read("ReadOne").or_else(|| read("Read"))
    }

    fn scheme(value: &Value) -> Option<u32> {
        match value {
            Value::U32(n) => Some(*n),
            Value::Value(inner) => scheme(inner),
            _ => None,
        }
    }
}
