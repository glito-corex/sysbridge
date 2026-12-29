//! Opens a real window and drives it from its own callbacks.

use std::cell::Cell;
use std::rc::Rc;

use system_lib::*;

#[test]
fn window_round_trip() {
    let mut app = Application::new();
    let mut window = Window::new("test");
    let input = TextInput::new("");
    let label = Label::new("before");
    let button = Button::new("go");
    let changes = Rc::new(Cell::new(0));
    let opened = Rc::new(Cell::new(false));

    input.on_change({
        let changes = changes.clone();
        move |_| changes.set(changes.get() + 1)
    });
    button.on_click({
        let (input, label) = (input.clone(), label.clone());
        move || label.set_text(&input.text())
    });
    window.add(input.clone());
    window.add(label.clone());
    window.on_open({
        let (window, input, label) = (window.clone(), input.clone(), label.clone());
        let opened = opened.clone();
        let mut window_handle = window.clone();
        move || {
            // Widgets can be added while the window is shown.
            window_handle.add(button.clone());
            window_handle.add_menu(Menu::new("File").item("Nothing", || {}));
            input.set_text("h\u{e9}llo \u{2713}");
            button.click();
            assert_eq!(label.text(), "h\u{e9}llo \u{2713}");
            window.set_size(Size {
                width: 400,
                height: 300,
            });
            assert_eq!(
                window.size(),
                Size {
                    width: 400,
                    height: 300
                }
            );
            window.set_title("renamed");
            opened.set(true);
            window.close();
        }
    });

    app.try_run(window).expect("window");

    assert!(opened.get());
    assert_eq!(changes.get(), 1);
    assert_eq!(input.text(), "h\u{e9}llo \u{2713}");
    assert_eq!(label.text(), "h\u{e9}llo \u{2713}");
}
