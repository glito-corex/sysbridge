//! Widgets, events, menus, dialogs, clipboard and system information.
#![windows_subsystem = "windows"]

use system_lib::*;

fn main() {
    let mut app = Application::new();
    let mut window = Window::new("system_lib demo");

    let input = TextInput::new("Type here");
    let status = Label::new("Ready");
    let copy = Button::new("Copy to clipboard");
    let about = Button::new("System information");

    input.on_change({
        let status = status.clone();
        move |text| status.set_text(&format!("{} characters", text.chars().count()))
    });
    copy.on_click({
        let (input, status) = (input.clone(), status.clone());
        move || match clipboard::set_text(&input.text()) {
            Ok(()) => status.set_text("Copied"),
            Err(error) => status.set_text(&error.to_string()),
        }
    });
    about.on_click(|| match system::info() {
        Ok(info) => dialogs::message(
            "System",
            &format!(
                "{} {} ({})\n{} logical processors\n{} MiB of memory",
                info.os_name,
                info.os_version,
                info.arch,
                info.cpu_count,
                info.total_memory / (1024 * 1024)
            ),
        ),
        Err(error) => dialogs::message("System", &error.to_string()),
    });

    let file = Menu::new("File")
        .item("Open...", {
            let status = status.clone();
            move || match dialogs::open_file() {
                Ok(Some(path)) => status.set_text(&path.display().to_string()),
                Ok(None) => status.set_text("Cancelled"),
                Err(error) => status.set_text(&error.to_string()),
            }
        })
        .separator()
        .item("Quit", Application::quit);

    window.on_close(|| dialogs::confirm("Quit", "Close the application?"));
    window.on_key_down({
        let window = window.clone();
        move |event| {
            if event.key == Key::Escape {
                window.close();
            }
        }
    });

    let enabled = CheckBox::new("Allow copying");
    enabled.set_checked(true);
    enabled.on_toggle({
        let copy = copy.clone();
        move |checked| copy.set_enabled(checked)
    });
    let mut other = Window::new("Second window");
    other.set_size(Size {
        width: 320,
        height: 200,
    });
    other.add(Label::new("Opened from the main window"));
    let open = Button::new("New window");
    open.on_click({
        let status = status.clone();
        move || {
            if let Err(error) = other.show() {
                status.set_text(&error.to_string());
            }
        }
    });

    let mut buttons = Row::new();
    buttons.add(copy);
    buttons.add(about);
    buttons.add(open);

    window.add_menu(file);
    window.add(status);
    window.add(input);
    window.add(enabled);
    window.add(buttons);
    app.run(window);
}
