//! Win32 backend for windows and widgets.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::ptr::{null, null_mut};
use std::rc::Rc;

use windows_sys::Win32::Foundation::{
    GetLastError, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DeleteObject, MapWindowPoints, COLOR_BTNFACE, HFONT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, SetProcessDpiAwarenessContext,
    SystemParametersInfoForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetKeyState};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::{last_error, wide};
use crate::gui::{arrange, flatten, Kind, MenuEntry, Slot, WidgetState, WindowState};
use crate::{Error, Key, KeyEvent, MouseButton, MouseEvent, Position, Result, Size};

pub(crate) type Handle = isize;

const WM_APP_OPEN: u32 = WM_APP + 1;
const CLASS_NAME: &str = "system_lib.Window";
const FIRST_MENU_ID: usize = 100;
const CHECKED: WPARAM = 1;

/// Menu callbacks of the running window, indexed by command id.
type MenuHandlers = RefCell<Vec<Rc<Slot<dyn FnMut()>>>>;

thread_local! {
    static RUNNING: Cell<bool> = const { Cell::new(false) };
    static FONT: Cell<HFONT> = const { Cell::new(null_mut()) };
    static MENU_HANDLERS: MenuHandlers = const { RefCell::new(Vec::new()) };
    static PANIC: RefCell<Option<Box<dyn Any + Send>>> = const { RefCell::new(None) };
}

fn hwnd(handle: Handle) -> HWND {
    handle as HWND
}

pub(crate) fn init() {
    // SAFETY: no pointers; fails harmlessly if awareness was already set.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    super::styles::enable();
}

/// Runs a callback, holding back panics so they never cross the FFI boundary.
fn guard<R>(callback: impl FnOnce() -> R) -> Option<R> {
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

struct RunGuard;

impl Drop for RunGuard {
    fn drop(&mut self) {
        RUNNING.set(false);
        MENU_HANDLERS.with(|m| m.borrow_mut().clear());
        let font = FONT.replace(null_mut());
        if !font.is_null() {
            // SAFETY: the font is ours and its windows are destroyed.
            unsafe { DeleteObject(font) };
        }
    }
}

pub(crate) fn run(state: &Rc<WindowState>) -> Result<()> {
    if RUNNING.replace(true) {
        return Err(Error::AlreadyRunning);
    }
    let _guard = RunGuard;
    let window = create(state)?;
    // SAFETY: `window` was just created on this thread.
    unsafe {
        ShowWindow(window, SW_SHOWNORMAL);
        PostMessageW(window, WM_APP_OPEN, 0, 0);
    }
    let result = message_loop(state, window);
    destroy(state);
    if let Some(payload) = PANIC.with(|p| p.borrow_mut().take()) {
        resume_unwind(payload);
    }
    result
}

/// Destroys the window if it still exists and discards the quit message.
fn destroy(state: &WindowState) {
    let Some(handle) = state.native.get() else {
        return;
    };
    // SAFETY: the handle is live; MSG is plain data.
    unsafe {
        DestroyWindow(hwnd(handle));
        let mut msg: MSG = std::mem::zeroed();
        while PeekMessageW(&mut msg, null_mut(), WM_QUIT, WM_QUIT, PM_REMOVE) != 0 {}
    }
}

fn register_class() -> Result<()> {
    let name = wide(CLASS_NAME);
    // SAFETY: the class structure is valid; the system copies the name.
    unsafe {
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: GetModuleHandleW(null()),
            hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE + 1) as usize as _,
            lpszMenuName: null(),
            lpszClassName: name.as_ptr(),
            hIconSm: null_mut(),
        };
        if RegisterClassExW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(last_error("RegisterClassExW"));
        }
    }
    Ok(())
}

fn create(state: &Rc<WindowState>) -> Result<HWND> {
    register_class()?;
    let class = wide(CLASS_NAME);
    let title = wide(&state.title.borrow());
    let (x, y) = state
        .position
        .get()
        .map_or((CW_USEDEFAULT, CW_USEDEFAULT), |p| (p.x, p.y));
    // SAFETY: strings are NUL-terminated and outlive the call.
    let window = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            x,
            y,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if window.is_null() {
        return Err(last_error("CreateWindowExW"));
    }
    let handle = window as Handle;
    replace_font(window);
    refresh_menu(handle, state);
    set_size(handle, state.size.get());
    // SAFETY: `state` outlives the window: `run` destroys it before returning.
    unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, Rc::as_ptr(state) as isize) };
    state.native.set(Some(handle));

    for widget in &state.all_widgets() {
        if let Err(error) = create_child(window, widget) {
            destroy(state);
            return Err(error);
        }
    }
    layout(window, state);
    state.size.set(client_size(window));
    record_position(window, state);
    Ok(window)
}

fn create_child(parent: HWND, widget: &WidgetState) -> Result<()> {
    if widget.kind.is_container() {
        return Ok(());
    }
    let (class, style, ex_style) = match widget.kind {
        Kind::Button => ("BUTTON", WS_TABSTOP | BS_PUSHBUTTON as u32, 0),
        Kind::Label => ("STATIC", 0, 0),
        Kind::CheckBox => ("BUTTON", WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0),
        Kind::Row | Kind::Column => unreachable!("containers have no control"),
        Kind::TextInput => ("EDIT", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE),
    };
    let class = wide(class);
    let text = wide(&widget.text.borrow());
    // SAFETY: system control classes; strings outlive the call.
    let child = unsafe {
        CreateWindowExW(
            ex_style,
            class.as_ptr(),
            text.as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            0,
            0,
            parent,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if child.is_null() {
        return Err(last_error("CreateWindowExW"));
    }
    widget.native.set(Some(child as Handle));
    apply_font(child);
    set_enabled(child as Handle, widget.enabled.get());
    if widget.kind == Kind::CheckBox {
        set_checked(child as Handle, widget.checked.get());
    }
    Ok(())
}

pub(crate) fn attach(window: Handle, state: &WindowState, widget: &Rc<WidgetState>) {
    let mut all = Vec::new();
    flatten(std::slice::from_ref(widget), &mut all);
    for item in &all {
        if let Err(error) = create_child(hwnd(window), item) {
            panic!("system_lib: {error}");
        }
    }
    layout(hwnd(window), state);
}

fn dpi(window: HWND) -> i32 {
    // SAFETY: returns 0 for an invalid window.
    match unsafe { GetDpiForWindow(window) } {
        0 => 96,
        value => value as i32,
    }
}

fn scale(value: i32, window: HWND) -> i32 {
    value * dpi(window) / 96
}

fn unscale(value: i32, window: HWND) -> i32 {
    value * 96 / dpi(window)
}

fn client_size(window: HWND) -> Size {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `rect` is writable.
    unsafe { GetClientRect(window, &mut rect) };
    Size {
        width: unscale(rect.right, window),
        height: unscale(rect.bottom, window),
    }
}

fn layout(window: HWND, state: &WindowState) {
    let roots = state.widgets.borrow().clone();
    for (widget, frame) in arrange(&roots, client_size(window).width) {
        if let Some(child) = widget.native.get() {
            // SAFETY: the child is a live window of `window`.
            unsafe {
                MoveWindow(
                    hwnd(child),
                    scale(frame.x, window),
                    scale(frame.y, window),
                    scale(frame.width, window),
                    scale(frame.height, window),
                    1,
                )
            };
        }
    }
}

/// Creates the message font for the window's DPI.
fn replace_font(window: HWND) {
    // SAFETY: NONCLIENTMETRICSW is plain data and `cbSize` is set.
    let font = unsafe {
        let mut metrics: NONCLIENTMETRICSW = std::mem::zeroed();
        metrics.cbSize = size_of::<NONCLIENTMETRICSW>() as u32;
        let ok = SystemParametersInfoForDpi(
            SPI_GETNONCLIENTMETRICS,
            metrics.cbSize,
            (&mut metrics as *mut NONCLIENTMETRICSW).cast(),
            0,
            dpi(window) as u32,
        );
        if ok == 0 {
            return;
        }
        CreateFontIndirectW(&metrics.lfMessageFont)
    };
    let old = FONT.replace(font);
    // SAFETY: `window` is live; the old font is replaced before deletion.
    unsafe {
        let mut child = GetWindow(window, GW_CHILD);
        while !child.is_null() {
            apply_font(child);
            child = GetWindow(child, GW_HWNDNEXT);
        }
        if !old.is_null() {
            DeleteObject(old);
        }
    }
}

fn apply_font(window: HWND) {
    let font = FONT.get();
    if !font.is_null() {
        // SAFETY: the font stays alive while the window exists.
        unsafe { SendMessageW(window, WM_SETFONT, font as WPARAM, 1) };
    }
}

pub(crate) fn refresh_menu(window: Handle, state: &WindowState) {
    let window = hwnd(window);
    let menus = state.menus.borrow().clone();
    if menus.is_empty() {
        return;
    }
    let mut handlers = Vec::new();
    // SAFETY: menu handles are created here; strings are copied by the system.
    unsafe {
        let bar = CreateMenu();
        for menu in &menus {
            let popup = CreatePopupMenu();
            for entry in menu.entries.borrow().iter() {
                match entry {
                    MenuEntry::Item { label, handler } => {
                        let label = wide(label);
                        let id = FIRST_MENU_ID + handlers.len();
                        AppendMenuW(popup, MF_STRING, id, label.as_ptr());
                        handlers.push(handler.clone());
                    }
                    MenuEntry::Separator => {
                        AppendMenuW(popup, MF_SEPARATOR, 0, null());
                    }
                }
            }
            let title = wide(&menu.title);
            AppendMenuW(bar, MF_POPUP, popup as usize, title.as_ptr());
        }
        let old = GetMenu(window);
        SetMenu(window, bar);
        if !old.is_null() {
            DestroyMenu(old);
        }
    }
    MENU_HANDLERS.with(|m| *m.borrow_mut() = handlers);
}

pub(crate) fn text(window: Handle) -> String {
    // SAFETY: the buffer length passed matches the buffer.
    unsafe {
        let length = GetWindowTextLengthW(hwnd(window)).max(0) as usize;
        let mut buffer = vec![0u16; length + 1];
        let copied = GetWindowTextW(hwnd(window), buffer.as_mut_ptr(), buffer.len() as i32);
        String::from_utf16_lossy(&buffer[..copied.max(0) as usize])
    }
}

pub(crate) fn set_text(window: Handle, text: &str) {
    let text = wide(text);
    // SAFETY: NUL-terminated and outlives the call.
    unsafe { SetWindowTextW(hwnd(window), text.as_ptr()) };
}

pub(crate) fn set_enabled(window: Handle, enabled: bool) {
    // SAFETY: no pointers.
    unsafe { EnableWindow(hwnd(window), enabled.into()) };
}

pub(crate) fn set_checked(window: Handle, checked: bool) {
    let value = if checked { CHECKED } else { 0 };
    // SAFETY: no pointers.
    unsafe { SendMessageW(hwnd(window), BM_SETCHECK, value, 0) };
}

pub(crate) fn click(window: Handle) {
    // SAFETY: no pointers.
    unsafe { SendMessageW(hwnd(window), BM_CLICK, 0, 0) };
}

pub(crate) fn close(window: Handle) {
    // SAFETY: no pointers; WM_DESTROY does the cleanup.
    unsafe { DestroyWindow(hwnd(window)) };
}

pub(crate) fn set_size(window: Handle, size: Size) {
    let window = hwnd(window);
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: scale(size.width, window),
        bottom: scale(size.height, window),
    };
    // SAFETY: `rect` is writable.
    unsafe {
        let has_menu = !GetMenu(window).is_null();
        AdjustWindowRectExForDpi(
            &mut rect,
            WS_OVERLAPPEDWINDOW,
            has_menu.into(),
            0,
            dpi(window) as u32,
        );
        SetWindowPos(
            window,
            null_mut(),
            0,
            0,
            rect.right - rect.left,
            rect.bottom - rect.top,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

pub(crate) fn set_position(window: Handle, position: Position) {
    // SAFETY: no pointers.
    unsafe {
        SetWindowPos(
            hwnd(window),
            null_mut(),
            position.x,
            position.y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}

fn record_position(window: HWND, state: &WindowState) {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `rect` is writable.
    if unsafe { GetWindowRect(window, &mut rect) } != 0 {
        state.position.set(Some(Position {
            x: rect.left,
            y: rect.top,
        }));
    }
}

fn message_loop(state: &WindowState, window: HWND) -> Result<()> {
    // SAFETY: MSG is plain data filled by GetMessageW.
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        loop {
            match GetMessageW(&mut msg, null_mut(), 0, 0) {
                0 => return Ok(()),
                -1 => return Err(last_error("GetMessageW")),
                _ => {}
            }
            if state.native.get().is_some() && GetAncestor(msg.hwnd, GA_ROOT) == window {
                guard(|| observe(state, window, &msg));
            }
            // Gives Tab navigation between controls.
            if state.native.get().is_some() && IsDialogMessageW(window, &msg) != 0 {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Reports input aimed at the window or any of its controls.
fn observe(state: &WindowState, window: HWND, msg: &MSG) {
    let button = match msg.message {
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            // SAFETY: reads this thread's keyboard state.
            let held = |vk: i32| unsafe { GetKeyState(vk) } < 0;
            let event = KeyEvent {
                key: key(msg.wParam as u32),
                shift: held(0x10),
                ctrl: held(0x11),
                alt: held(0x12),
            };
            state.on_key_down.call(|f| f(event));
            return;
        }
        WM_LBUTTONDOWN => MouseButton::Left,
        WM_RBUTTONDOWN => MouseButton::Right,
        WM_MBUTTONDOWN => MouseButton::Middle,
        _ => return,
    };
    let mut point = POINT {
        x: i32::from(msg.lParam as u16 as i16),
        y: i32::from((msg.lParam >> 16) as u16 as i16),
    };
    // SAFETY: one writable point.
    unsafe { MapWindowPoints(msg.hwnd, window, &mut point, 1) };
    let event = MouseEvent {
        button,
        x: unscale(point.x, window),
        y: unscale(point.y, window),
    };
    state.on_mouse_down.call(|f| f(event));
}

fn key(code: u32) -> Key {
    match code {
        0x08 => Key::Backspace,
        0x09 => Key::Tab,
        0x0D => Key::Enter,
        0x1B => Key::Escape,
        0x20 => Key::Space,
        0x25 => Key::Left,
        0x26 => Key::Up,
        0x27 => Key::Right,
        0x28 => Key::Down,
        0x2E => Key::Delete,
        0x30..=0x39 | 0x41..=0x5A => Key::Character(code as u8 as char),
        0x70..=0x87 => Key::Function((code - 0x6F) as u8),
        _ => Key::Unknown,
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: the pointer is null or the live state stored by `create`.
    let state =
        unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const WindowState).as_ref() };
    if let Some(state) = state {
        if guard(|| handle_message(state, window, message, wparam, lparam)).unwrap_or(false) {
            return 0;
        }
    }
    // SAFETY: forwards the unchanged arguments.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Returns `true` if the message needs no default processing.
fn handle_message(
    state: &WindowState,
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> bool {
    match message {
        WM_APP_OPEN => {
            state.on_open.call(|f| f());
        }
        WM_COMMAND => command(state, wparam, lparam),
        WM_SIZE if wparam != SIZE_MINIMIZED as WPARAM => {
            layout(window, state);
            let size = client_size(window);
            if state.size.replace(size) != size {
                state.on_resize.call(|f| f(size));
            }
        }
        WM_MOVE => {
            // SAFETY: no pointers.
            if unsafe { IsIconic(window) } == 0 {
                record_position(window, state);
            }
        }
        WM_DPICHANGED => {
            replace_font(window);
            // SAFETY: for this message, `lparam` points to the suggested RECT.
            unsafe {
                let rect = &*(lparam as *const RECT);
                SetWindowPos(
                    window,
                    null_mut(),
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            layout(window, state);
        }
        WM_CLOSE => {
            let allowed = state.on_close.call(|f| f()).unwrap_or(true);
            if allowed && state.native.get().is_some() {
                close(window as Handle);
            }
        }
        WM_DESTROY => {
            // Controls still exist here: keep their text readable afterwards.
            for widget in &state.all_widgets() {
                if let Some(child) = widget.native.take() {
                    *widget.text.borrow_mut() = text(child);
                }
            }
            state.native.set(None);
            // SAFETY: detaches the state pointer and ends the loop.
            unsafe {
                SetWindowLongPtrW(window, GWLP_USERDATA, 0);
                PostQuitMessage(0);
            }
        }
        _ => return false,
    }
    true
}

fn command(state: &WindowState, wparam: WPARAM, lparam: LPARAM) {
    let low = wparam & 0xFFFF;
    let notification = ((wparam >> 16) & 0xFFFF) as u32;
    if lparam == 0 {
        let handler = low
            .checked_sub(FIRST_MENU_ID)
            .and_then(|index| MENU_HANDLERS.with(|m| m.borrow().get(index).cloned()));
        if let Some(handler) = handler {
            handler.call(|f| f());
        }
        return;
    }
    let widget = state
        .all_widgets()
        .into_iter()
        .find(|w| w.native.get() == Some(lparam));
    let Some(widget) = widget else {
        return;
    };
    match widget.kind {
        Kind::Button if notification == BN_CLICKED => {
            widget.on_click.call(|f| f());
        }
        Kind::CheckBox if notification == BN_CLICKED => {
            // SAFETY: no pointers.
            let state = unsafe { SendMessageW(lparam as HWND, BM_GETCHECK, 0, 0) };
            let checked = state == CHECKED as LRESULT;
            widget.checked.set(checked);
            widget.on_toggle.call(|f| f(checked));
        }
        Kind::TextInput if notification == EN_CHANGE => {
            let value = text(lparam);
            widget.text.borrow_mut().clone_from(&value);
            widget.on_change.call(|f| f(&value));
        }
        _ => {}
    }
}
