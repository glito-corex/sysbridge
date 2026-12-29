//! Native modal dialogs.

use std::path::PathBuf;

use crate::{platform, Result};

/// Shows a message with an OK button.
pub fn message(title: &str, text: &str) {
    platform::dialogs::message(title, text);
}

/// Asks a yes/no question. Returns `true` for yes.
pub fn confirm(title: &str, text: &str) -> bool {
    platform::dialogs::confirm(title, text)
}

/// Asks for an existing file. `None` means the user cancelled.
pub fn open_file() -> Result<Option<PathBuf>> {
    platform::dialogs::file(false)
}

/// Asks where to save a file. `None` means the user cancelled.
pub fn save_file() -> Result<Option<PathBuf>> {
    platform::dialogs::file(true)
}
