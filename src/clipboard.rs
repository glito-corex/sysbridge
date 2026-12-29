//! Text clipboard.

use crate::{platform, Result};

/// Reads the clipboard text, or `None` if it holds no text.
pub fn get_text() -> Result<Option<String>> {
    platform::clipboard::get_text()
}

/// Replaces the clipboard content with `text`.
pub fn set_text(text: &str) -> Result<()> {
    platform::clipboard::set_text(text)
}
