//! The app's open windows ([`Windows`]) and the routing of a window's event to one of them or to
//! the cat's window ([`route_event`]).

use super::{Host, Outcome, Raise, UiError, UiWindow};
use crate::ui::{Action, Model, Surface};
use std::time::Instant;
use winit::event::WindowEvent;
use winit::window::WindowId;

/// The app's open windows: at most one of each [`Surface`].
pub struct Windows<W = UiWindow> {
    open: Vec<(Surface, W)>,
}

impl<W> Default for Windows<W> {
    fn default() -> Windows<W> {
        Windows { open: vec![] }
    }
}

impl<W: Host> Windows<W> {
    /// None open.
    pub fn new() -> Windows<W> {
        Windows::default()
    }

    pub fn is_open(&self, surface: Surface) -> bool {
        self.get(surface).is_some()
    }

    /// None is open.
    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    pub fn get(&self, surface: Surface) -> Option<&W> {
        self.open
            .iter()
            .find(|(s, _)| *s == surface)
            .map(|(_, w)| w)
    }

    pub fn get_mut(&mut self, surface: Surface) -> Option<&mut W> {
        self.open
            .iter_mut()
            .find(|(s, _)| *s == surface)
            .map(|(_, w)| w)
    }

    /// Opens `surface`'s window (`open` makes it, painted and shown) and raises it; or raises it
    /// if it is open. Either way through `raise`, the only way a window comes to the front.
    pub fn open_or_raise(
        &mut self,
        surface: Surface,
        open: impl FnOnce() -> Result<W, UiError>,
        raise: &mut dyn Raise<W>,
    ) -> Result<(), UiError> {
        if let Some(window) = self.get(surface) {
            raise.raise(window);
            return Ok(());
        }
        let window = open()?;
        raise.raise(&window);
        self.open.push((surface, window));
        Ok(())
    }

    /// The event of the window `id`, if it is an open one's: its surface and what its view
    /// asked for; the window dropped if the event closed it. `None`: not ours.
    pub fn route(
        &mut self,
        id: WindowId,
        event: &WindowEvent,
        model: &dyn Fn() -> Model,
    ) -> Option<(Surface, Vec<Action>)> {
        let i = self.open.iter().position(|(_, w)| w.id() == id)?;
        let (surface, window) = &mut self.open[i];
        let surface = *surface;
        let (actions, outcome) = window.window_event(event, model);
        if outcome == Outcome::Close {
            self.open.remove(i);
        }
        Some((surface, actions))
    }

    /// `surface`'s window, if open, lays out again at the loop's turn ([`Host::wake`]).
    pub fn wake(&mut self, surface: Surface) {
        if let Some(window) = self.get_mut(surface) {
            window.wake();
        }
    }

    /// Closes `surface`'s window, if open: dropped whole.
    pub fn close(&mut self, surface: Surface) {
        self.open.retain(|(s, _)| *s != surface);
    }

    /// When the loop must wake for a window's paint; `None` when none is due (none open).
    pub fn due(&self) -> Option<Instant> {
        self.open.iter().filter_map(|(_, w)| w.due()).min()
    }

    /// Paints the windows due by `now` (`model` makes the app's model for a pass): what their
    /// views asked for; a window whose view asked to close is dropped.
    pub fn paint_if_due(
        &mut self,
        now: Instant,
        model: &dyn Fn() -> Model,
    ) -> Vec<(Surface, Vec<Action>)> {
        let mut asked = vec![];
        self.open.retain_mut(|(surface, window)| {
            let (actions, outcome) = window.paint_if_due(now, model);
            if !actions.is_empty() {
                asked.push((*surface, actions));
            }
            outcome == Outcome::Keep
        });
        asked
    }
}

/// The cat's window as the loop routes to it: Linux's presenter (Windows' cat window isn't
/// winit's, and gets its messages in its own window procedure).
pub trait CatWindow {
    fn id(&self) -> WindowId;
    fn window_event(&mut self, event: &WindowEvent);
}

/// Where a window's event went.
#[derive(Clone, PartialEq, Debug)]
pub enum Routed {
    /// To an open window of the app's: what its view asked for.
    Ui(Surface, Vec<Action>),
    /// To the cat's window.
    Cat,
    /// To nobody: a closed window's late events (`Destroyed` after it was dropped).
    Nobody,
}

/// The event of the window `id` to that window: an open one of `windows`, else `cat` if it is
/// the cat's window, else nobody.
pub fn route_event<W: Host>(
    windows: &mut Windows<W>,
    cat: Option<&mut dyn CatWindow>,
    id: WindowId,
    event: &WindowEvent,
    model: &dyn Fn() -> Model,
) -> Routed {
    if let Some((surface, actions)) = windows.route(id, event, model) {
        return Routed::Ui(surface, actions);
    }
    match cat {
        Some(cat) if cat.id() == id => {
            cat.window_event(event);
            Routed::Cat
        }
        _ => Routed::Nobody,
    }
}
