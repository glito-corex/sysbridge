use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::{flatten, set_window, Menu, Slot, Widget, WidgetState};
use crate::platform::gui as backend;
use crate::{KeyEvent, MouseEvent, Position, Result, Size};

/// Menu callbacks of a shown window, indexed by command id.
type MenuHandlers = Vec<Rc<Slot<dyn FnMut()>>>;

pub(crate) struct WindowState {
    pub(crate) title: RefCell<String>,
    pub(crate) size: Cell<Size>,
    pub(crate) position: Cell<Option<Position>>,
    pub(crate) widgets: RefCell<Vec<Rc<WidgetState>>>,
    pub(crate) menus: RefCell<Vec<Menu>>,
    pub(crate) native: Cell<Option<backend::Handle>>,
    /// Backend resources of the shown window.
    pub(crate) font: Cell<isize>,
    pub(crate) menu_handlers: RefCell<MenuHandlers>,
    pub(crate) on_open: Slot<dyn FnMut()>,
    pub(crate) on_resize: Slot<dyn FnMut(Size)>,
    pub(crate) on_close: Slot<dyn FnMut() -> bool>,
    pub(crate) on_key_down: Slot<dyn FnMut(KeyEvent)>,
    pub(crate) on_mouse_down: Slot<dyn FnMut(MouseEvent)>,
}

impl WindowState {
    /// Every widget of the window, including those inside containers.
    pub(crate) fn all_widgets(&self) -> Vec<Rc<WidgetState>> {
        let roots = self.widgets.borrow().clone();
        let mut all = Vec::new();
        flatten(&roots, &mut all);
        all
    }

    pub(crate) fn release_callbacks(&self) {
        self.on_open.clear();
        self.on_resize.clear();
        self.on_close.clear();
        self.on_key_down.clear();
        self.on_mouse_down.clear();
        let widgets = self.all_widgets();
        widgets.iter().for_each(|w| w.release_callbacks());
        let menus = self.menus.borrow().clone();
        menus.iter().for_each(Menu::release_callbacks);
    }
}

/// A top-level window. Widgets are stacked vertically in the order added;
/// use [`Row`](crate::Row) to place some side by side.
///
/// Cloning gives another handle to the same window.
#[derive(Clone)]
pub struct Window(Rc<WindowState>);

impl Window {
    /// Creates a window, 640 by 480 logical pixels, shown by
    /// [`Application::run`](crate::Application::run).
    pub fn new(title: &str) -> Self {
        Window(Rc::new(WindowState {
            title: RefCell::new(title.to_owned()),
            size: Cell::new(Size {
                width: 640,
                height: 480,
            }),
            position: Cell::new(None),
            widgets: RefCell::default(),
            menus: RefCell::default(),
            native: Cell::new(None),
            font: Cell::new(0),
            menu_handlers: RefCell::default(),
            on_open: Slot::default(),
            on_resize: Slot::default(),
            on_close: Slot::default(),
            on_key_down: Slot::default(),
            on_mouse_down: Slot::default(),
        }))
    }

    /// Shows this window while the application runs, or brings it to the front
    /// if it is already shown. The application ends when its last window
    /// closes.
    ///
    /// The first window is shown by [`Application::run`](crate::Application::run);
    /// call this from a callback to open others.
    pub fn show(&self) -> Result<()> {
        backend::show(&self.0)
    }

    /// Whether the window is currently shown.
    pub fn is_open(&self) -> bool {
        self.0.native.get().is_some()
    }

    /// Adds a widget or container. A widget already placed is ignored.
    pub fn add(&mut self, widget: impl Widget) {
        let widget = widget.state();
        if widget.placed.replace(true) {
            return;
        }
        self.0.widgets.borrow_mut().push(widget.clone());
        set_window(&widget, &Rc::downgrade(&self.0));
        if let Some(handle) = self.0.native.get() {
            backend::attach(handle, &self.0, &widget);
        }
    }

    /// Adds a menu to the menu bar.
    pub fn add_menu(&mut self, menu: Menu) {
        self.0.menus.borrow_mut().push(menu);
        if let Some(handle) = self.0.native.get() {
            backend::refresh_menu(handle, &self.0);
        }
    }

    /// Window title.
    pub fn title(&self) -> String {
        self.0.title.borrow().clone()
    }

    /// Changes the title.
    pub fn set_title(&self, title: &str) {
        *self.0.title.borrow_mut() = title.to_owned();
        if let Some(handle) = self.0.native.get() {
            backend::set_text(handle, title);
        }
    }

    /// Size of the content area.
    pub fn size(&self) -> Size {
        self.0.size.get()
    }

    /// Resizes the content area.
    pub fn set_size(&self, size: Size) {
        match self.0.native.get() {
            // The resize notification records the size the system applied.
            Some(handle) => backend::set_size(handle, size),
            None => self.0.size.set(size),
        }
    }

    /// Position on screen, if known.
    pub fn position(&self) -> Option<Position> {
        self.0.position.get()
    }

    /// Moves the window.
    pub fn set_position(&self, position: Position) {
        self.0.position.set(Some(position));
        if let Some(handle) = self.0.native.get() {
            backend::set_position(handle, position);
        }
    }

    /// Closes the window without calling [`Window::on_close`].
    pub fn close(&self) {
        if let Some(handle) = self.0.native.get() {
            backend::close(handle);
        }
    }

    /// Called once, when the window is on screen.
    pub fn on_open(&self, handler: impl FnMut() + 'static) {
        self.0.on_open.set(Box::new(handler));
    }

    /// Called when the content area changes size.
    pub fn on_resize(&self, handler: impl FnMut(Size) + 'static) {
        self.0.on_resize.set(Box::new(handler));
    }

    /// Called when the user asks to close. Return `false` to stay open.
    pub fn on_close(&self, handler: impl FnMut() -> bool + 'static) {
        self.0.on_close.set(Box::new(handler));
    }

    /// Called for key presses in the window or any of its widgets.
    pub fn on_key_down(&self, handler: impl FnMut(KeyEvent) + 'static) {
        self.0.on_key_down.set(Box::new(handler));
    }

    /// Called for mouse button presses in the window or its widgets.
    pub fn on_mouse_down(&self, handler: impl FnMut(MouseEvent) + 'static) {
        self.0.on_mouse_down.set(Box::new(handler));
    }

    pub(crate) fn state(&self) -> &Rc<WindowState> {
        &self.0
    }
}
