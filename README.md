# pin-navigator

A small terminal app that keeps a list of pinned directories and jumps to them
quickly. Move through the pins, drill into their subdirectories in columns, and
press Enter to change your shell's directory to the highlighted one.

Works from PowerShell 7, Windows PowerShell 5.1, Command Prompt, and Git Bash.
Written in Rust with [ratatui](https://ratatui.rs).

## Install (prebuilt release)

1. Download `pin-navigator-v<version>-x86_64-pc-windows-msvc.zip` from the
   [Releases](../../releases) page and extract it.
2. Open a terminal in the extracted folder and run:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\install.ps1
   ```

3. **Close every terminal window** (including Windows Terminal) and open a new
   one. Then run:

   ```powershell
   pin-navigator
   ```

The installer needs no administrator rights. It copies four files into
`%USERPROFILE%\bin`, adds that folder to your user `PATH`, and adds one
dot-source line to `Documents\PowerShell\profile.ps1` (PowerShell 7),
`Documents\WindowsPowerShell\profile.ps1` (Windows PowerShell 5.1) and
`~/.bashrc` (Git Bash). Those lines sit between
`# >>> pin-navigator >>>` and `# <<< pin-navigator >>>` markers, so running
the installer again just rewrites them.

Hints:

- `.\install.ps1 -DryRun` prints the planned changes without touching anything.
- To remove it again, use `uninstall.ps1`. Your pins are kept.
- The installer warns if it finds another `pin-navigator-bin.exe` on your
  `PATH`, such as one left behind by `cargo install`.

## Install from source

Requires a stable Rust toolchain (1.85 or newer).

```sh
cargo build --release
cargo install --path . --locked
```

Then either run `.\install.ps1` (it picks up `target\release\pin-navigator-bin.exe`),
or point your shell profiles at the wrappers in `shell\`. The wrappers prefer a
`pin-navigator-bin.exe` next to themselves and otherwise use the one on your
`PATH`, so the `cargo install` copy works without moving anything.

## Why there are two names

A program cannot change its parent shell's directory, so `pin-navigator` is a
thin wrapper: it runs `pin-navigator-bin`, reads the chosen path from a temp
file, and changes directory itself.

- `pin-navigator-bin.exe` - the TUI.
- `pin-navigator` - the wrapper: a PowerShell function, a batch file for cmd,
  or a bash function.

The wrappers look for `pin-navigator-bin.exe` **next to themselves** and only
fall back to the one on your `PATH`. That way an old copy elsewhere on the
`PATH` cannot shadow the installed one.

## Shell setup without the installer

Copy `pin-navigator-bin.exe` and the three `shell\` wrappers into a folder on
your `PATH`, then:

### PowerShell 7 and Windows PowerShell 5.1

Add this line to `profile.ps1` in `Documents\PowerShell` (7) and/or
`Documents\WindowsPowerShell` (5.1):

```powershell
. "$env:USERPROFILE\bin\pin-navigator.ps1"
```

`profile.ps1` is loaded by every host, so this covers the console, Windows
Terminal, VS Code, and the ISE. Open a new shell afterwards.

### bash

Add this line to `~/.bashrc`:

```bash
. "$HOME/bin/pin-navigator.bash"
```

In Git Bash on Windows the wrapper converts the chosen Windows path with
`cygpath` before changing directory. WSL is not supported.

### Command Prompt

Put `pin-navigator.bat` in a folder on your `PATH`. Keep the file name; the
command is `pin-navigator`.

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
- WSL is not supported.
- No mouse support, no browsing above a pinned directory, and no automatic
  learning of frequently used directories.
- No network access and no telemetry.

## Troubleshooting

- `pin-navigator` is not recognized: profile lines only load in new shells.
  Close every terminal window, or run `. $PROFILE` in the current one.
- The command prints a path but does not change directory: you are running
  `pin-navigator-bin` directly. Use `pin-navigator` instead.
- Windows PowerShell 5.1 does nothing: profiles may be disabled by execution
  policy. `Get-ExecutionPolicy -Scope CurrentUser` should not be `Restricted`.

## Development

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests live next to the code in `#[cfg(test)] mod tests` blocks. The app can be
run directly with `cargo run`; it prints the chosen path to stdout unless
`--out <FILE>` is given.

### Making a release

1. Bump `version` in `Cargo.toml` and commit.
2. Tag it: `git tag v0.2.0 && git push origin v0.2.0`.
3. The `Release` workflow builds the Windows zip and attaches it to the GitHub
   release. Locally, `./scripts/package.ps1` produces the same file in `dist\`.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
