# system_lib

One Rust API for native operating system features.

**Status:** early. Windows 10 (1703) or later only. Linux is **not** implemented.

```rust
use system_lib::*;

fn main() {
    let mut app = Application::new();
    let mut window = Window::new("My application");
    let button = Button::new("Click me");
    window.add(button);
    app.run(window);
}
```

## Use

```toml
[dependencies]
system_lib = { git = "https://github.com/glito-corex/sysbridge.git" }
```

It is a plain `rlib`: no DLL to ship.

## What exists

| Area | Content |
| --- | --- |
| GUI | several windows, buttons, check boxes, labels, single-line inputs, rows and columns, menus, keyboard, mouse, resize, position |
| Dialogs | message, confirm, open file, save file |
| Clipboard | text |
| System | OS version, CPU count, memory, computer and user names |
| `fs`, `env`, `process` | the standard library modules, re-exported |

Not yet: modal or owned windows, free positioning of widgets, removing widgets, other widgets, notifications, console control, custom drawing.

## Layout

- `src/gui`, `src/*.rs`: the public API, defined once for every OS.
- `src/platform/windows`: the Win32 backend. A Linux backend goes in `src/platform/linux` and provides the same internal functions.

## Build

GitHub Actions (`.github/workflows/ci.yml`) formats, checks, lints, tests and builds on Windows. The built examples are attached to each run as `examples-windows-x64`.

`demo.exe` shows the widgets, menu, dialogs and clipboard.
