//! Which windows are open, and the message loop that serves them.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::ptr::null_mut;
use std::rc::Rc;

use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetAncestor, GetMessageW, IsDialogMessageW, PeekMessageW, PostQuitMessage,
    TranslateMessage, GA_ROOT, MSG, PM_REMOVE, WM_QUIT,
};

use super::{gui, last_error};
use crate::gui::WindowState;
use crate::{Error, Result};

thread_local! {
    static RUNNING: Cell<bool> = const { Cell::new(false) };
    /// Every window shown during this run. It keeps their state alive.
    static WINDOWS: RefCell<Vec<Rc<WindowState>>> = const { RefCell::new(Vec::new()) };
    static PANIC: RefCell<Option<Box<dyn Any + Send>>> = const { RefCell::new(None) };
}

/// Runs a callback, holding back panics so they never cross the FFI boundary.
pub(super) fn guard<R>(callback: impl FnOnce() -> R) -> Option<R> {
    match catch_unwind(AssertUnwindSafe(callback)) {
        Ok(value) => Some(value),
        Err(payload) => {
            PANIC.with(|p| {
                p.borrow_mut().get_or_insert(payload);
            });
            // SAFETY: ends this thread's message loop.
            unsafe { PostQuitMessage(1) };
            None
        }
    }
}

pub(crate) fn run(main: &Rc<WindowState>) -> Result<()> {
    if RUNNING.replace(true) {
        return Err(Error::AlreadyRunning);
    }
    let result = open(main).and_then(|()| message_loop());
    shut_down();
    if let Some(payload) = PANIC.with(|p| p.borrow_mut().take()) {
        resume_unwind(payload);
    }
    result
}

pub(crate) fn show(state: &Rc<WindowState>) -> Result<()> {
    if !RUNNING.get() {
        return Err(Error::NotRunning);
    }
    match state.native.get() {
        Some(handle) => {
            gui::focus(handle);
            Ok(())
        }
        None => open(state),
    }
}

/// Closes every window, which ends the loop.
pub(crate) fn quit() {
    for state in windows() {
        if let Some(handle) = state.native.get() {
            gui::close(handle);
        }
    }
}

fn open(state: &Rc<WindowState>) -> Result<()> {
    WINDOWS.with(|w| {
        let mut list = w.borrow_mut();
        if !list.iter().any(|known| Rc::ptr_eq(known, state)) {
            list.push(state.clone());
        }
    });
    gui::open(state)
}

fn windows() -> Vec<Rc<WindowState>> {
    WINDOWS.with(|w| w.borrow().clone())
}

fn shut_down() {
    quit();
    // SAFETY: MSG is plain data. Discards a pending quit message.
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while PeekMessageW(&mut msg, null_mut(), WM_QUIT, WM_QUIT, PM_REMOVE) != 0 {}
    }
    for state in windows() {
        state.release_callbacks();
    }
    let closed = WINDOWS.with(|w| std::mem::take(&mut *w.borrow_mut()));
    drop(closed);
    RUNNING.set(false);
}

fn message_loop() -> Result<()> {
    // SAFETY: MSG is plain data filled by GetMessageW.
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        // Checked here, so a callback may close one window and open another.
        while windows().iter().any(|w| w.native.get().is_some()) {
            match GetMessageW(&mut msg, null_mut(), 0, 0) {
                0 => break,
                -1 => return Err(last_error("GetMessageW")),
                _ => {}
            }
            let root = GetAncestor(msg.hwnd, GA_ROOT);
            let target = windows()
                .into_iter()
                .find(|w| w.native.get() == Some(root as gui::Handle));
            if let Some(state) = target {
                guard(|| gui::observe(&state, root, &msg));
                // Gives Tab navigation between controls.
                if state.native.get().is_some() && IsDialogMessageW(root, &msg) != 0 {
                    continue;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}
