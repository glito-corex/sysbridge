use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::{Slot, WindowState};
use crate::platform::gui as backend;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Button,
    Label,
    TextInput,
    CheckBox,
    Row,
    Column,
}

impl Kind {
    pub(crate) fn is_container(self) -> bool {
        matches!(self, Kind::Row | Kind::Column)
    }
}

pub(crate) struct WidgetState {
    pub(crate) kind: Kind,
    pub(crate) text: RefCell<String>,
    pub(crate) enabled: Cell<bool>,
    /// Set while the widget exists on screen.
    pub(crate) native: Cell<Option<backend::Handle>>,
    pub(crate) on_click: Slot<dyn FnMut()>,
    pub(crate) on_change: Slot<dyn FnMut(&str)>,
    pub(crate) checked: Cell<bool>,
    pub(crate) on_toggle: Slot<dyn FnMut(bool)>,
    pub(crate) children: RefCell<Vec<Rc<WidgetState>>>,
    /// Whether the widget already belongs to a window or a container.
    pub(crate) placed: Cell<bool>,
    pub(crate) window: RefCell<Weak<WindowState>>,
}

impl WidgetState {
    pub(super) fn new(kind: Kind, text: &str) -> Rc<Self> {
        Rc::new(WidgetState {
            kind,
            text: RefCell::new(text.to_owned()),
            enabled: Cell::new(true),
            native: Cell::new(None),
            on_click: Slot::default(),
            on_change: Slot::default(),
            checked: Cell::new(false),
            on_toggle: Slot::default(),
            children: RefCell::default(),
            placed: Cell::new(false),
            window: RefCell::default(),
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
        self.on_toggle.clear();
    }
}

/// Appends `widgets` and everything they contain, parents first.
pub(crate) fn flatten(widgets: &[Rc<WidgetState>], out: &mut Vec<Rc<WidgetState>>) {
    for widget in widgets {
        out.push(widget.clone());
        let children = widget.children.borrow().clone();
        flatten(&children, out);
    }
}

/// Records the window that now holds `widget` and its content.
pub(crate) fn set_window(widget: &Rc<WidgetState>, window: &Weak<WindowState>) {
    let mut all = Vec::new();
    flatten(std::slice::from_ref(widget), &mut all);
    for item in all {
        *item.window.borrow_mut() = window.clone();
    }
}

fn add_child(parent: &Rc<WidgetState>, child: Rc<WidgetState>) {
    let mut inside = Vec::new();
    flatten(std::slice::from_ref(&child), &mut inside);
    // Refuse a second parent, and a container placed inside itself.
    if child.placed.get() || inside.iter().any(|w| Rc::ptr_eq(w, parent)) {
        return;
    }
    child.placed.set(true);
    parent.children.borrow_mut().push(child.clone());
    let window = parent.window.borrow().clone();
    set_window(&child, &window);
    if let Some(window) = window.upgrade() {
        if let Some(handle) = window.native.get() {
            backend::attach(handle, &window, &child);
        }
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

widget!(
    CheckBox,
    Kind::CheckBox,
    "A box that can be checked, with a caption."
);

macro_rules! container {
    ($name:ident, $kind:expr, $doc:literal) => {
        #[doc = $doc]
        ///
        /// A widget can be placed only once; further additions are ignored.
        #[derive(Clone)]
        pub struct $name(Rc<WidgetState>);

        impl $name {
            /// Creates an empty container.
            pub fn new() -> Self {
                $name(WidgetState::new($kind, ""))
            }

            /// Adds a widget, or another container.
            pub fn add(&mut self, widget: impl Widget) {
                add_child(&self.0, widget.state());
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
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

container!(
    Row,
    Kind::Row,
    "Places widgets side by side, sharing the width equally."
);
container!(Column, Kind::Column, "Stacks widgets vertically.");

impl CheckBox {
    /// Whether the box is checked.
    pub fn is_checked(&self) -> bool {
        self.0.checked.get()
    }

    /// Checks or unchecks the box, without calling [`CheckBox::on_toggle`].
    pub fn set_checked(&self, checked: bool) {
        self.0.checked.set(checked);
        if let Some(handle) = self.0.native.get() {
            backend::set_checked(handle, checked);
        }
    }

    /// Sets the function called when the user checks or unchecks the box.
    pub fn on_toggle(&self, handler: impl FnMut(bool) + 'static) {
        self.0.on_toggle.set(Box::new(handler));
    }

    /// Clicks the box as the user would. Does nothing if it is not shown.
    pub fn click(&self) {
        if let Some(handle) = self.0.native.get() {
            backend::click(handle);
        }
    }
}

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
