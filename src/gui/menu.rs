use std::cell::RefCell;
use std::rc::Rc;

use super::Slot;

/// A drop-down menu in a window's menu bar.
///
/// ```no_run
/// # use system_lib::Menu;
/// let file = Menu::new("File").item("New", || {}).separator().item("Quit", || {});
/// ```
#[derive(Clone)]
pub struct Menu {
    pub(crate) title: String,
    pub(crate) entries: Rc<RefCell<Vec<MenuEntry>>>,
}

#[derive(Clone)]
pub(crate) enum MenuEntry {
    Item {
        label: String,
        handler: Rc<Slot<dyn FnMut()>>,
    },
    Separator,
}

impl Menu {
    /// Creates an empty menu with the given title.
    pub fn new(title: &str) -> Self {
        Menu {
            title: title.to_owned(),
            entries: Rc::default(),
        }
    }

    /// Adds a clickable item.
    pub fn item(self, label: &str, on_select: impl FnMut() + 'static) -> Self {
        let handler: Rc<Slot<dyn FnMut()>> = Rc::default();
        handler.set(Box::new(on_select));
        self.entries.borrow_mut().push(MenuEntry::Item {
            label: label.to_owned(),
            handler,
        });
        self
    }

    /// Adds a separator line.
    pub fn separator(self) -> Self {
        self.entries.borrow_mut().push(MenuEntry::Separator);
        self
    }

    pub(crate) fn release_callbacks(&self) {
        for entry in self.entries.borrow().iter() {
            if let MenuEntry::Item { handler, .. } = entry {
                handler.clear();
            }
        }
    }
}
