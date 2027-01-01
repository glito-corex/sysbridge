use super::Window;
use crate::{platform, Result};

/// The application. Create it before any window content is shown.
#[derive(Debug)]
pub struct Application {
    // Keeps the type `!Send`: the UI belongs to one thread.
    _ui_thread: std::marker::PhantomData<*const ()>,
}

impl Application {
    /// Initializes the application (DPI awareness, visual styles).
    pub fn new() -> Self {
        platform::gui::init();
        Application {
            _ui_thread: std::marker::PhantomData,
        }
    }

    /// Closes every window, which makes [`Application::run`] return.
    /// [`Window::on_close`] is not called.
    pub fn quit() {
        platform::gui::quit();
    }

    /// Shows `window` and processes events until every window has closed.
    ///
    /// Callbacks are released when this returns.
    ///
    /// # Panics
    /// Panics if the window cannot be created. Use [`Application::try_run`]
    /// to handle that case.
    pub fn run(&mut self, window: Window) {
        if let Err(error) = self.try_run(window) {
            panic!("system_lib: {error}");
        }
    }

    /// Like [`Application::run`], returning failures instead of panicking.
    pub fn try_run(&mut self, window: Window) -> Result<()> {
        platform::gui::run(window.state())
    }
}

impl Default for Application {
    fn default() -> Self {
        Self::new()
    }
}
