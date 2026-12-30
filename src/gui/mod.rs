//! Platform-neutral GUI objects. The backend reads their state.

mod application;
mod layout;
mod menu;
mod widgets;
mod window;

pub use application::Application;
pub use menu::Menu;
pub use widgets::{Button, CheckBox, Column, Label, Row, TextInput, Widget};
pub use window::Window;

pub(crate) use layout::arrange;
pub(crate) use menu::MenuEntry;
pub(crate) use widgets::{flatten, set_window, Kind, WidgetState};
pub(crate) use window::WindowState;

use std::cell::RefCell;

/// Storage for a user callback that may be re-entered or replaced while running.
pub(crate) struct Slot<F: ?Sized>(RefCell<Option<Box<F>>>);

impl<F: ?Sized> Default for Slot<F> {
    fn default() -> Self {
        Slot(RefCell::new(None))
    }
}

impl<F: ?Sized> Slot<F> {
    pub(crate) fn set(&self, handler: Box<F>) {
        *self.0.borrow_mut() = Some(handler);
    }

    pub(crate) fn clear(&self) {
        let old = self.0.borrow_mut().take();
        drop(old);
    }

    /// Runs the handler without holding a borrow. Nested calls do nothing.
    pub(crate) fn call<R>(&self, invoke: impl FnOnce(&mut F) -> R) -> Option<R> {
        let mut handler = self.0.borrow_mut().take()?;
        let result = invoke(&mut handler);
        let mut slot = self.0.borrow_mut();
        if slot.is_none() {
            *slot = Some(handler);
        }
        Some(result)
    }
}
