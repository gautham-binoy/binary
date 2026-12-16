# Binary

**Turn your Android phone into a Linux App Dock, Live Widget Display, Control Deck, and Secondary Screen — over Wi-Fi or USB, without turning on Android Developer Options.**

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/gautham-binoy/binary/actions/workflows/ci.yml/badge.svg)](https://github.com/gautham-binoy/binary/actions/workflows/ci.yml)

---

## Highlights

- **No Developer Options / No ADB Required**:
  - **Wi-Fi**: Auto-discovers your Linux host on the LAN via mDNS (`_binarydeck._tcp.`) using Avahi + Android `NsdManager`, with QR code and manual IP:port fallback.
  - **USB (Android Open Accessory / AOA)**: Uses `libusb-1.0` on Linux and Android's `UsbManager` accessory APIs so a standard USB cable works plug-and-play without enabling Developer Options or USB Debugging.
- **Linux Host App & Service Toggle (`linux/`)**:
  - Built in Rust (`eframe`/`egui`, `tokio`, `tray-icon`, `zbus`, `sysinfo`).
  - Turn the background host service **On or Off** anytime from the GUI header, the system tray icon, or run headless (`binary-linux --headless`).
  - **Host-Controlled Phone Layout**: Choose which pages and sections are shown on the phone, toggle default landscape mode, customize shortcuts, pick theme colors, and configure dock layout (`Bottom`, `Left`, `Grid`).
  - **App Dock Customizer**: Automatically scans `.desktop` applications and PNG icons on your Linux system and pushes updates live to your phone.
- **Android Companion App (`android/`)**:
  - Native Kotlin + Jetpack Compose + Material 3, landscape-optimized with a 1-tap orientation lock toggle.
  - **3-Page Swipe Flow**:
    1. **Widgets (Home)**: Auto-resizing bento grid (Clock, CPU/RAM/Temp/Network System Monitor, MPRIS Media Player, Custom Script widgets).
    2. **Controls & Dock (Swipe Right)**: Workspaces switcher (Hyprland), Media + Master Volume controls, customizable Shortcuts, and your Linux App Dock.
    3. **Secondary Display (Swipe Again)**: Extend your desktop (`BINARY-1` headless output on Hyprland) or mirror your primary screen with touch-to-cursor input and a corner-collapsed floating menu.

---

## Architecture

```text
┌─────────────────────────────┐         Wi-Fi (WebSocket + mDNS)         ┌─────────────────────────────┐
│        Linux Host           │ ◄──────────────────────────────────────► │      Android Companion      │
│      (linux/ - Rust)        │                                          │  (android/ - Kotlin/Compose)│
│                             │         USB (AOA Bulk Framing)           │                             │
│ • Service On/Off & Tray     │ ◄──────────────────────────────────────► │ • Page 1: Widgets Home      │
│ • Dock & Widget Studio      │    [channel:1][len:4][JSON / Frame]      │ • Page 2: Controls & Dock   │
│ • Telemetry / MPRIS / Hypr  │                                          │ • Page 3: Secondary Screen  │
│ • Virtual Display Streamer  │                                          │ • NsdManager + UsbManager   │
└─────────────────────────────┘                                          └─────────────────────────────┘
```

See [docs/protocol.md](docs/protocol.md) for the full wire framing and message specification.

---

## Repository Layout

```text
binary/
├── linux/                  # Rust Linux host daemon, GUI configurator, and tray app
│   ├── src/                # Service, Wi-Fi WS, USB AOA (libusb FFI), telemetry, screen, UI
│   ├── packaging/          # udev rules (99-binary-aoa.rules) and binary.desktop
│   └── install.sh          # Local release build & desktop launcher installer
├── android/                # Kotlin + Jetpack Compose Android app
│   └── app/src/main/       # Transports (Wi-Fi WS, USB AOA, NSD), ViewModel, Compose UI
├── docs/
│   └── protocol.md         # Shared Wi-Fi WebSocket & USB AOA protocol spec
├── .github/                # CI workflow, issue templates, PR template
├── CONTRIBUTING.md
├── CODE_OF_CONDUCT.md
├── SECURITY.md
└── LICENSE                 # MIT
```

---

## Getting Started

### 1. Linux Host Setup

#### System Dependencies

- **Arch / Omarchy**:
  ```bash
  sudo pacman -S --needed rust libusb gtk3 libayatana-appindicator avahi grim
  ```
- **Ubuntu / Debian**:
  ```bash
  sudo apt install -y build-essential pkg-config libusb-1.0-0-dev libgtk-3-dev \
    libayatana-appindicator3-dev libxdo-dev avahi-daemon avahi-utils grim ffmpeg
  ```
- **Fedora**:
  ```bash
  sudo dnf install -y rust cargo pkg-config libusb1-devel gtk3-devel \
    libayatana-appindicator-gtk3-devel libxdo-devel avahi avahi-tools grim ffmpeg
  ```

> **Optional runtime tools**:
> - `avahi-daemon` running (for automatic Wi-Fi mDNS discovery; manual IP & QR always work without it)
> - `grim` (Wayland) or `ffmpeg` (X11) for Secondary Screen streaming
> - `ydotool` / `wtype` (Wayland) or `xdotool` (X11) for remote click/key injection

#### Build & Install

```bash
cd linux
./install.sh
```

Or run directly from source:

```bash
cd linux
cargo run --release
# Headless daemon mode (no GUI window):
cargo run --release -- --headless
# Start minimized to system tray:
cargo run --release -- --minimized
```

#### Enable Non-Root USB AOA (Recommended for USB without Developer Options)

```bash
sudo cp linux/packaging/99-binary-aoa.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

---

### 2. Android App Setup

#### Requirements
- Android 8.0+ (`minSdk = 26`, `targetSdk = 35`)
- JDK 17+ and Android SDK Platform 35

#### Build & Install APK

```bash
cd android
./gradlew assembleDebug
```

The debug APK is generated at `android/app/build/outputs/apk/debug/app-debug.apk`. Install it by transferring the APK to your phone (or via `adb install -r app/build/outputs/apk/debug/app-debug.apk`).

---

## Connecting Your Phone

1. Open **Binary Host** on Linux and make sure the header badge says **SERVICE ON**.
2. Open **Binary** on your Android phone:
   - **Wi-Fi**: Tap the connection icon (top-right) and pick your Linux PC from **Discovered on Wi-Fi**, or enter the LAN IP and port (`57421`).
   - **USB (No Developer Options)**: Plug in a USB cable between your phone and Linux PC and accept the Android *"Open Binary with this USB accessory?"* prompt.

---

## Troubleshooting

- **Wi-Fi host not discovered automatically**: Verify `avahi-daemon` is active (`systemctl status avahi-daemon`), port `57421/tcp` is allowed through your firewall (`ufw allow 57421/tcp`), or connect using the manual IP shown in **Overview & Connection**.
- **USB phone detected but permission denied**: Install `linux/packaging/99-binary-aoa.rules` into `/etc/udev/rules.d/` and replug your USB cable.
- **Secondary screen Extend mode**: Uses `hyprctl output create headless BINARY-1` on Hyprland (tested on Hyprland 0.57.2 with Lua dispatchers and `grim`). Other Wayland compositors and X11 automatically use mirror capture.

---

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before opening a pull request.

## License

Licensed under the [MIT License](LICENSE) — Copyright (c) 2026 Gautham Binoy.
