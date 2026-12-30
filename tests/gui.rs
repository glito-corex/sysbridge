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

    let check = CheckBox::new("check");
    let toggled = Rc::new(Cell::new(false));
    check.on_toggle({
        let toggled = toggled.clone();
        move |checked| toggled.set(checked)
    });
    let mut row = Row::new();
    let mut column = Column::new();
    column.add(Label::new("nested"));
    row.add(column);
    window.add(row.clone());
    let late = CheckBox::new("late");

    app.try_run(window).expect("window");
    assert!(!toggled.get());
    assert!(!late.is_checked());

    let mut window = Window::new("containers");
    let mut other = Row::new();
    window.add(other.clone());
    window.on_open({
        let (window, check, late) = (window.clone(), check.clone(), late.clone());
        move || {
            other.add(check.clone());
            other.add(late.clone());
            late.set_checked(true);
            check.click();
            assert!(check.is_checked());
            assert!(late.is_checked());
            window.close();
        }
    });
    app.try_run(window).expect("second window");
    assert!(toggled.get());

    assert!(opened.get());
    assert_eq!(changes.get(), 1);
    assert_eq!(input.text(), "h\u{e9}llo \u{2713}");
    assert_eq!(label.text(), "h\u{e9}llo \u{2713}");
}
