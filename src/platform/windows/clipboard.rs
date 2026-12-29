use std::ptr::{null, null_mut};
use std::{thread, time::Duration};

use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE};

use super::{last_error, wide};
use crate::Result;

const CF_UNICODETEXT: u32 = 13;

/// An open clipboard, owned by a hidden message-only window.
struct Clipboard(HWND);

impl Clipboard {
    fn open() -> Result<Self> {
        let class = wide("STATIC");
        // SAFETY: a system class and a message-only parent; no pointers are kept.
        let owner = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null(),
            )
        };
        if owner.is_null() {
            return Err(last_error("CreateWindowExW"));
        }
        // Another process may hold the clipboard briefly.
        for _ in 0..20 {
            // SAFETY: `owner` is a valid window.
            if unsafe { OpenClipboard(owner) } != 0 {
                return Ok(Clipboard(owner));
            }
            thread::sleep(Duration::from_millis(10));
        }
        let error = last_error("OpenClipboard");
        // SAFETY: `owner` was created above.
        unsafe { DestroyWindow(owner) };
        Err(error)
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        // SAFETY: the clipboard is open and the window is ours.
        unsafe {
            CloseClipboard();
            DestroyWindow(self.0);
        }
    }
}

pub(crate) fn get_text() -> Result<Option<String>> {
    let _clipboard = Clipboard::open()?;
    // SAFETY: the clipboard is open; the block is only read while locked and
    // the read is bounded by its size.
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
            return Ok(None);
        }
        let block = GetClipboardData(CF_UNICODETEXT);
        if block.is_null() {
            return Err(last_error("GetClipboardData"));
        }
        let data = GlobalLock(block) as *const u16;
        if data.is_null() {
            return Err(last_error("GlobalLock"));
        }
        let units = std::slice::from_raw_parts(data, GlobalSize(block) / 2);
        let length = units.iter().position(|&u| u == 0).unwrap_or(units.len());
        let text = String::from_utf16_lossy(&units[..length]);
        GlobalUnlock(block);
        Ok(Some(text))
    }
}

pub(crate) fn set_text(text: &str) -> Result<()> {
    let units = wide(text);
    let _clipboard = Clipboard::open()?;
    // SAFETY: the block is large enough for `units`; the system owns it after a
    // successful SetClipboardData, and we free it otherwise.
    unsafe {
        if EmptyClipboard() == 0 {
            return Err(last_error("EmptyClipboard"));
        }
        let block = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
        if block.is_null() {
            return Err(last_error("GlobalAlloc"));
        }
        let data = GlobalLock(block) as *mut u16;
        if data.is_null() {
            let error = last_error("GlobalLock");
            GlobalFree(block);
            return Err(error);
        }
        std::ptr::copy_nonoverlapping(units.as_ptr(), data, units.len());
        GlobalUnlock(block);
        if SetClipboardData(CF_UNICODETEXT, block).is_null() {
            let error = last_error("SetClipboardData");
            GlobalFree(block);
            return Err(error);
        }
    }
    Ok(())
}
