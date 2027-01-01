pub(crate) mod clipboard;
pub(crate) mod dialogs;
pub(crate) mod gui;
mod lifecycle;
mod styles;
pub(crate) mod system;

use windows_sys::Win32::Foundation::GetLastError;

use crate::Error;

/// NUL-terminated UTF-16 copy of `text`.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn last_error(operation: &'static str) -> Error {
    // SAFETY: reads the calling thread's last error code.
    let code = unsafe { GetLastError() };
    Error::Os { operation, code }
}
