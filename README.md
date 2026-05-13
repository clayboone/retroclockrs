# RetroClock RS

A retro, analog clock for your desktop, written in Rust.

## Features

- Frameless analog clock with transparent background
- Always-on-top desktop behavior
- Config sidecar for resizing and settings
- Persisted window position and app settings
- Windows system tray integration

## Requirements

- Windows 10/11
- Rust toolchain (for source builds)

## Build From Source

```bash
cargo build --release --bin retroclockrs
```

The binary will be generated at:

- `target/release/retroclockrs.exe`

## Run (dev)

```bash
cargo run --bin retroclockrs
```

## Configuration

Runtime state is persisted to:

- `%LOCALAPPDATA%\\retroclockrs\\state.toml`

Fallback path when `LOCALAPPDATA` is unavailable:

- `%APPDATA%\\retroclockrs\\state.toml`

## Releases

Prebuilt Windows binaries are attached to GitHub Releases.

## License

This project is licensed under the GNU General Public License v3.0 or later.
See the LICENSE file for details.
