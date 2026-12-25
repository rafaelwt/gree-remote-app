<p align="center">
  <img src="assets/icon.png" alt="Gree Remote App Icon" width="96">
</p>

<h1 align="center">Gree Remote App</h1>

<p align="center">
  <img alt="License" src="https://img.shields.io/github/license/rafaelwt/gree-remote-app">
  <img alt="Release" src="https://img.shields.io/github/v/release/rafaelwt/gree-remote-app">
  <img alt="Last Commit" src="https://img.shields.io/github/last-commit/rafaelwt/gree-remote-app">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-1.99-000000?logo=rust&logoColor=white">
  <img alt="egui" src="https://img.shields.io/badge/egui-0.31-2B7BB9">
  <img alt="Platform" src="https://img.shields.io/badge/Platform-Linux%20%7C%20Windows%20%7C%20macOS-1F2937">
</p>

<p align="center">
  A native, 100% Safe Rust desktop remote control for Gree Smart Air Conditioners over the local network, built with <code>egui</code> / <code>eframe</code>.
</p>

<p align="center">
  <img src="assets/screenshot.png" alt="Gree Remote App Screenshot" width="380">
</p>

## Table of Contents

- [About](#about)
- [Features](#features)
- [Tech Stack](#tech-stack)
- [Architecture](#architecture)
- [Project Structure](#project-structure)
- [Getting Started](#getting-started)
- [Useful Commands](#useful-commands)
- [Troubleshooting](#troubleshooting)
- [Roadmap](#roadmap)
- [Contributing](#contributing)
- [Acknowledgments](#acknowledgments)
- [License](#license)

## About

Gree Smart Air Conditioners expose a local UDP JSON protocol on port `7000`, allowing full control without relying on cloud servers. **Gree Remote App** provides a fast, lightweight cross-platform desktop interface (**Linux, Windows, and macOS**) with zero C++ or OpenSSL dependencies to discover, bind, monitor, and control Gree units directly on your LAN.

## Features

| Feature | Description |
|---|---|
| Local discovery | Finds devices via UDP broadcast, automatic `/24` unicast subnet sweep, or manual IP entry |
| Dual encryption | Supports both `AES-128-ECB` and `AES-128-GCM` with automatic fallback during device binding |
| Full climate control | Power toggle, target temperature (`16–30 °C`), mode (`Auto`, `Cool`, `Dry`, `Fan`, `Heat`), and fan speed |
| Airflow & extras | Vertical/horizontal swing, LED display light, Turbo, Quiet, Sleep, X-Fan, Health, Saving, Fresh Air, and 8 °C guard |
| Live sensor & polling | Displays the unit's internal ambient temperature sensor (`TemSen`) with optional 10-second auto-refresh |
| Timer & clock sync | Schedule power ON/OFF (`30m`, `1h`, `2h`, `3h`, or custom minutes) using the AC's native `setT` + clock sync (with automatic app-side fallback) |
| Cross-platform System Tray | Minimizes to the system tray on **Linux** (`ksni`), **Windows 11**, and **macOS** (`tray-icon`) with quick Show/Hide, Power toggle, and Refresh actions |
| Single instance | Launching the app again shows the window that is already running instead of opening a second copy |
| CLI scan mode | Includes a `--scan` flag to discover, bind, and print device status directly in the terminal |

## Tech Stack

| Layer | Technology |
|---|---|
| Language | Rust (Edition 2024, tested with `rustc 1.99.1`) |
| GUI Framework | `eframe` / `egui` `0.31` |
| Cryptography | `aes` `0.8`, `ecb` `0.1`, `aes-gcm` `0.10`, `base64` `0.22` (pure Rust) |
| Serialization | `serde` `1`, `serde_json` `1` |
| Networking | `std::net::UdpSocket`, `if-addrs` `0.13` |

## Architecture

The UI runs on the main thread while all UDP discovery, binding, status polling, and control commands execute on a dedicated background worker thread communicating through `std::sync::mpsc` channels so the interface stays responsive.

```mermaid
graph LR
    U[User] --> UI[egui / eframe UI]
    UI -->|mpsc::Sender| W[Network Worker Thread]
    W -->|mpsc::Receiver| UI
    W --> C[Gree Client & Crypto]
    C -->|UDP :7000 AES-ECB / AES-GCM| AC[Gree Air Conditioner]
```

## Project Structure

```text
src/
├── main.rs            # Entry point (eframe native window & --scan CLI mode)
├── app.rs             # egui layout, state management, timer, and background worker
├── single_instance.rs # Single-instance lock; a second launch shows the running window
├── tray.rs            # Cross-platform System Tray (ksni on Linux, tray-icon on Windows/macOS)
├── ui/
│   ├── theme.rs       # Dark theme visuals and dynamic mode accent palette
│   ├── icons.rs       # 100% vector icon library drawn with egui::Painter
│   └── widgets.rs     # Circular thermostat dial, segmented bars, and toggle tiles
└── gree/
    ├── crypto.rs      # AES-128-ECB & AES-128-GCM encryption + lenient Base64 decoding
    ├── protocol.rs    # Gree JSON envelopes, enums, and status parsing
    ├── client.rs      # Broadcast/unicast discovery, bind fallback, status, and commands
    └── storage.rs     # Local JSON cache (~/.config/gree-remote-app/devices.json)
```

## Getting Started

> Setup last verified: 2026-11 · Linux (x86_64) + `rustc 1.99.1` / `cargo 1.99.1`

### Prerequisites

- Rust toolchain (`rustc` and `cargo`) supporting **Edition 2024** (`rustc >= 1.85`)
- A Gree-compatible air conditioner connected to the same local network (UDP port `7000`)

### Installation & Run

**Pre-built binaries (GitHub Releases):** Download the latest release for **Windows** (`.exe`), **macOS** (`.dmg`), or **Linux** (`.tar.gz`) from the [Releases](https://github.com/rafaelwt/gree-remote-app/releases) page.

#### Linux: Install, Update & Uninstall

**Install from `.tar.gz` (no `sudo` required):**

```bash
tar -xzf gree-remote-app-linux-x86_64.tar.gz
cd gree-remote-app-linux-x86_64
./install-user.sh
```

This installs the binary to `~/.local/bin/`, the desktop launcher to `~/.local/share/applications/` (appears under **Utilities** and **Internet** in KDE/GNOME), and the icon to `~/.local/share/icons/hicolor/256x256/apps/`.

**Install on Arch Linux / CachyOS (`PKGBUILD`):**

```bash
cd packaging/arch
makepkg -si
```

**Update:**
- **`.tar.gz` install:** Download the newer `.tar.gz` from Releases, extract it, and re-run `./install-user.sh`. Your saved device cache (`~/.config/gree-remote-app/devices.json`) is preserved.
- **Arch / CachyOS:** Pull the latest changes and re-run `makepkg -si`.

**Uninstall:**

```bash
# If installed with ./install-user.sh
rm -f ~/.local/bin/gree-remote-app \
      ~/.local/share/applications/gree-remote-app.desktop \
      ~/.local/share/icons/hicolor/256x256/apps/gree-remote-app.png
# Optional: also remove cached device IP/keys
rm -rf ~/.config/gree-remote-app

# If installed with Arch PKGBUILD
sudo pacman -R gree-remote-app
```

**Build from source:**

```bash
git clone https://github.com/rafaelwt/gree-remote-app.git
cd gree-remote-app
cargo run --release
```

### Verify

- Launch the desktop app with `cargo run` — it will automatically scan your local subnet and display discovered units.
- Or verify connectivity from the terminal without opening a window:

```bash
cargo run -- --scan
```

## Useful Commands

| Command | Description |
|---|---|
| `cargo run` | Build and launch the desktop GUI in debug mode |
| `cargo run --release` | Build and launch the optimized desktop GUI |
| `cargo run -- --scan` | Discover, bind, and print live AC status in the terminal |
| `cargo run -- --scan --ip 192.168.1.100` | Probe a specific AC IP address directly |
| `cargo test` | Run unit tests (ECB/GCM round-trips, Base64 decoding, and the single-instance lock) |

## Troubleshooting

#### No devices found during automatic scan
- **Symptom:** The app finishes scanning and reports no Gree devices found.
- **Cause:** Some routers block UDP broadcasts between Ethernet and Wi-Fi, host firewalls drop broadcast replies, or the AC is on a different subnet.
- **Solution:** Enter the AC's IP address directly in the top **IP** input field and click **Conectar** (or test with `cargo run -- --scan --ip <device-ip>`).

#### `Bind failed` or timeout on newer firmware (`V2.0.0`+)
- **Symptom:** The unit responds to `scan` but fails or times out during `bind`.
- **Cause:** Newer Gree firmwares require `AES-128-GCM` for binding even when `scan` replies in `AES-128-ECB`.
- **Solution:** The client automatically falls back from ECB to GCM on timeout. Ensure UDP port `7000` is reachable and retry **Escanear red**.

## Roadmap

- Support Fahrenheit (`TemUn` / `TemRec`) display and control
- Multi-slot weekly schedules (`setT`)

## Contributing

Contributions are welcome:

1. Fork the repository.
2. Create a feature branch (`git checkout -b feat/my-feature`).
3. Make your changes and verify with `cargo test` and `cargo build`.
4. Open a Pull Request describing the change.

## Acknowledgments

- Protocol specification and reverse-engineering reference from [tomikaa87/gree-remote](https://github.com/tomikaa87/gree-remote).
- GUI powered by [emilk/egui](https://github.com/emilk/egui).

## License

This project is licensed under the MIT License — see the [LICENSE](LICENSE) file for details.
