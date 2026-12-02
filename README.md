# pin-navigator

A small terminal app that keeps a list of pinned directories and jumps to them
quickly. Move through the pins, drill into their subdirectories in columns, and
press Enter to change your shell's directory to the highlighted one.

Works from PowerShell, Command Prompt, and bash. Written in Rust with
[ratatui](https://ratatui.rs).

## Build and install

Requires a stable Rust toolchain.

```sh
cargo build --release
cargo install --path . --locked
```

`cargo install` puts `pin-navigator-bin` in Cargo's bin directory (usually
`~/.cargo/bin`, or `%CARGO_HOME%\bin` on Windows), which is normally already on
your `PATH`.

The binary is named `pin-navigator-bin`. The `pin-navigator` command comes from
the shell wrapper you install below.

## Key map

| Mode | Key | Action |
| --- | --- | --- |
| Browsing | Up / Down | Move in the current column |
| Browsing | Right | Enter the highlighted directory |
| Browsing | Left | Go to the parent (no-op at the pin column) |
| Browsing | H | Jump back to the pin list |
| Browsing | P | Open the add-pin popup |
| Browsing | D | Open the unpin confirmation (pin column only) |
| Browsing | . (period) | Show or hide hidden directories |
| Browsing | Enter | Change directory to the highlight and exit |
| Browsing | Esc / Ctrl+C | Exit without changing directory |
| Add popup | Characters / Backspace | Edit the path |
| Add popup | Enter / Esc | Confirm / close |
| Confirm popup | Y | Unpin |
| Confirm popup | N / Enter / Esc | Cancel (the default is No) |
| Any popup | Ctrl+C | Exit without changing directory |

Only directories are listed, never files. Hidden directories are hidden until
you press `.`.

## Shell setup

A program cannot change its parent shell's directory, so each shell uses a thin
wrapper that calls `pin-navigator-bin` and then changes directory itself.

### PowerShell (7 and Windows PowerShell 5.1)

Add this line to `$PROFILE`:

```powershell
. "<path-to-repo>\shell\pin-navigator.ps1"
```

PowerShell 7 and Windows PowerShell 5.1 use different profile files, so add it
to both if you use both. Create the profile folder first if it does not exist.
Open a new shell afterwards.

### bash

Add this line to `~/.bashrc`:

```bash
. /path/to/pin-navigator/shell/pin-navigator.bash
```

In Git Bash on Windows the wrapper converts the chosen Windows path with
`cygpath` before changing directory.

### Command Prompt

Copy `shell\pin-navigator.bat` into a folder on your `PATH`. Keep the file name;
the command is `pin-navigator`.

## Pins file

Pins are stored as JSON in the standard config directory:

- Windows: `%APPDATA%\pin-navigator\pins.json`
- Linux/macOS: `~/.config/pin-navigator/pins.json`

The file is created on first use. A corrupt file is reported and never
overwritten.

## Known limits in version 1

- Inside `cmd`, paths with non-ASCII characters may need `chcp 65001` first, and
  paths containing `%` are not supported. Use PowerShell or bash for those.
- Very long paths (over 260 characters) may fail in `cmd`.
- No mouse support, no browsing above a pinned directory, and no automatic
  learning of frequently used directories.
- No network access and no telemetry.

## Development

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests live next to the code in `#[cfg(test)] mod tests` blocks. The app can be
run directly with `cargo run`; it prints the chosen path to stdout unless
`--out <FILE>` is given.
