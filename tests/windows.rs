//! Several windows in one application. Runs real windows.

use std::cell::RefCell;
use std::rc::Rc;

use system_lib::*;

#[test]
fn second_window_outlives_the_first_and_can_reopen() {
    let mut app = Application::new();
    let main = Window::new("main");
    let mut second = Window::new("second");
    let input = TextInput::new("start");
    second.add(input.clone());
    let log = Rc::new(RefCell::new(Vec::new()));

    assert_eq!(second.show(), Err(Error::NotRunning));

    main.on_open({
        let (main, second) = (main.clone(), second.clone());
        let log = log.clone();
        move || {
            log.borrow_mut().push("main");
            // Closing one window and opening another keeps the loop running.
            main.close();
            second.show().expect("show");
        }
    });
    second.on_open({
        let (second, input) = (second.clone(), input.clone());
        let log = log.clone();
        let mut visits = 0;
        move || {
            visits += 1;
            log.borrow_mut().push("second");
            if visits == 1 {
                input.set_text("kept");
                second.close();
                assert!(!second.is_open());
                second.show().expect("reopen");
            } else {
                assert_eq!(input.text(), "kept");
                Application::quit();
            }
        }
    });

    app.try_run(main.clone()).expect("run");

    assert_eq!(*log.borrow(), ["main", "second", "second"]);
    assert!(!main.is_open() && !second.is_open());
}
