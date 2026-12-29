//! Modern control styles (Common Controls 6) without requiring a manifest
//! in the application.

use std::cell::Cell;

use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::ApplicationInstallationAndServicing::{
    ActivateActCtx, CreateActCtxW, ACTCTXW,
};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

const ACTCTX_FLAG_RESOURCE_NAME_VALID: u32 = 0x008;
/// Resource of shell32.dll holding a Common Controls 6 manifest.
const SHELL32_MANIFEST: usize = 124;

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
}

/// Activates the styles for the current thread. On failure the controls keep
/// the classic look.
pub(super) fn enable() {
    if ENABLED.replace(true) {
        return;
    }
    let mut directory = [0u16; 260];
    // SAFETY: the length passed matches the buffer.
    let length = unsafe { GetSystemDirectoryW(directory.as_mut_ptr(), directory.len() as u32) };
    if length == 0 || length as usize >= directory.len() {
        return;
    }
    let mut source = directory[..length as usize].to_vec();
    source.extend("\\shell32.dll\0".encode_utf16());
    // SAFETY: ACTCTXW is plain data; `source` outlives the call.
    unsafe {
        let mut context: ACTCTXW = std::mem::zeroed();
        context.cbSize = size_of::<ACTCTXW>() as u32;
        context.dwFlags = ACTCTX_FLAG_RESOURCE_NAME_VALID;
        context.lpSource = source.as_ptr();
        context.lpResourceName = SHELL32_MANIFEST as *const u16;
        let handle = CreateActCtxW(&context);
        if handle != INVALID_HANDLE_VALUE {
            // Left active for the lifetime of the UI thread.
            let mut cookie = 0;
            ActivateActCtx(handle, &mut cookie);
        }
    }
}
