//! `system_lib`: one API for native operating system features.
//!
//! The public API is defined once, in this crate's common modules, and forwards
//! to a private per-OS backend. Only Windows is implemented today.
//!
//! ```no_run
//! use system_lib::*;
//!
//! let mut app = Application::new();
//! let mut window = Window::new("My application");
//! let button = Button::new("Click me");
//! window.add(button);
//! app.run(window);
//! ```
#![warn(missing_docs)]

#[cfg(not(target_os = "windows"))]
compile_error!("system_lib only implements Windows for now");

pub mod clipboard;
pub mod dialogs;
mod error;
mod events;
mod gui;
mod platform;
pub mod system;

pub use error::{Error, Result};
pub use events::{Key, KeyEvent, MouseButton, MouseEvent, Position, Size};
pub use gui::{Application, Button, CheckBox, Column, Label, Menu, Row, TextInput, Widget, Window};

// Already portable in the standard library: re-exported, not wrapped.
pub use std::{env, fs, process};
