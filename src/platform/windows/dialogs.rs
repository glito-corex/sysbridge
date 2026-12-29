use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO,
};

use super::wide;
use crate::{Error, Result};

fn message_box(title: &str, text: &str, style: u32) -> i32 {
    let (title, text) = (wide(title), wide(text));
    // SAFETY: both strings are NUL-terminated and outlive the call.
    unsafe { MessageBoxW(GetActiveWindow(), text.as_ptr(), title.as_ptr(), style) }
}

pub(crate) fn message(title: &str, text: &str) {
    message_box(title, text, MB_OK | MB_ICONINFORMATION);
}

pub(crate) fn confirm(title: &str, text: &str) -> bool {
    message_box(title, text, MB_YESNO | MB_ICONQUESTION) == IDYES
}

pub(crate) fn file(save: bool) -> Result<Option<PathBuf>> {
    let mut buffer = vec![0u16; 32768];
    // SAFETY: OPENFILENAMEW is a plain C struct for which zero is valid.
    let mut options: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    options.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    options.lpstrFile = buffer.as_mut_ptr();
    options.nMaxFile = buffer.len() as u32;
    options.Flags = OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
    options.Flags |= if save {
        OFN_OVERWRITEPROMPT
    } else {
        OFN_FILEMUSTEXIST
    };
    // SAFETY: `options` and `buffer` are valid for the duration of the call.
    let accepted = unsafe {
        options.hwndOwner = GetActiveWindow();
        if save {
            GetSaveFileNameW(&mut options)
        } else {
            GetOpenFileNameW(&mut options)
        }
    };
    if accepted == 0 {
        // SAFETY: reads the last common dialog error.
        let code = unsafe { CommDlgExtendedError() };
        return match code {
            0 => Ok(None),
            code => Err(Error::Os {
                operation: "file dialog",
                code,
            }),
        };
    }
    let length = buffer.iter().position(|&u| u == 0).unwrap_or(buffer.len());
    Ok(Some(OsString::from_wide(&buffer[..length]).into()))
}
