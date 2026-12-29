//! The smallest application: identical source on every supported OS.

use system_lib::*;

fn main() {
    let mut app = Application::new();

    let mut window = Window::new("My application");

    let button = Button::new("Click me");

    window.add(button);

    app.run(window);
}
