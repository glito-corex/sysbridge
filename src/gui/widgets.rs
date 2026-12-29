use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::Slot;
use crate::platform::gui as backend;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Button,
    Label,
    TextInput,
}

pub(crate) struct WidgetState {
    pub(crate) kind: Kind,
    pub(crate) text: RefCell<String>,
    pub(crate) enabled: Cell<bool>,
    /// Set while the widget exists on screen.
    pub(crate) native: Cell<Option<backend::Handle>>,
    pub(crate) on_click: Slot<dyn FnMut()>,
    pub(crate) on_change: Slot<dyn FnMut(&str)>,
}

impl WidgetState {
    fn new(kind: Kind, text: &str) -> Rc<Self> {
        Rc::new(WidgetState {
            kind,
            text: RefCell::new(text.to_owned()),
            enabled: Cell::new(true),
            native: Cell::new(None),
            on_click: Slot::default(),
            on_change: Slot::default(),
        })
    }

    fn text(&self) -> String {
        match self.native.get() {
            Some(handle) => backend::text(handle),
            None => self.text.borrow().clone(),
        }
    }

    fn set_text(&self, text: &str) {
        *self.text.borrow_mut() = text.to_owned();
        if let Some(handle) = self.native.get() {
            backend::set_text(handle, text);
        }
    }

    fn set_enabled(&self, enabled: bool) {
        self.enabled.set(enabled);
        if let Some(handle) = self.native.get() {
            backend::set_enabled(handle, enabled);
        }
    }

    pub(crate) fn release_callbacks(&self) {
        self.on_click.clear();
        self.on_change.clear();
    }
}

mod sealed {
    pub trait Sealed {
        #[allow(private_interfaces)]
        fn state(&self) -> std::rc::Rc<super::WidgetState>;
    }
}

/// Anything that can be added to a [`Window`](crate::Window).
pub trait Widget: sealed::Sealed {}

macro_rules! widget {
    ($name:ident, $kind:expr, $doc:literal) => {
        #[doc = $doc]
        ///
        /// Cloning gives another handle to the same widget. A callback that
        /// captures its own widget is released when the event loop ends.
        #[derive(Clone)]
        pub struct $name(Rc<WidgetState>);

        impl $name {
            /// Creates the widget with its initial text.
            pub fn new(text: &str) -> Self {
                $name(WidgetState::new($kind, text))
            }

            /// Current text.
            pub fn text(&self) -> String {
                self.0.text()
            }

            /// Replaces the text.
            pub fn set_text(&self, text: &str) {
                self.0.set_text(text);
            }

            /// Enables or disables user interaction.
            pub fn set_enabled(&self, enabled: bool) {
                self.0.set_enabled(enabled);
            }

            /// Whether the widget accepts user interaction.
            pub fn is_enabled(&self) -> bool {
                self.0.enabled.get()
            }
        }

        impl sealed::Sealed for $name {
            #[allow(private_interfaces)]
            fn state(&self) -> Rc<WidgetState> {
                self.0.clone()
            }
        }

        impl Widget for $name {}
    };
}

widget!(Button, Kind::Button, "A push button.");
widget!(Label, Kind::Label, "A line of static text.");
widget!(TextInput, Kind::TextInput, "A single-line text field.");

impl Button {
    /// Sets the function called when the button is clicked.
    pub fn on_click(&self, handler: impl FnMut() + 'static) {
        self.0.on_click.set(Box::new(handler));
    }

    /// Clicks the button as the user would. Does nothing if it is not shown.
    pub fn click(&self) {
        if let Some(handle) = self.0.native.get() {
            backend::click(handle);
        }
    }
}

impl TextInput {
    /// Sets the function called when the text changes, by the user or by
    /// [`TextInput::set_text`] while shown.
    pub fn on_change(&self, handler: impl FnMut(&str) + 'static) {
        self.0.on_change.set(Box::new(handler));
    }
}
