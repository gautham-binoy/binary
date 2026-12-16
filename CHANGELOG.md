# Changelog

All notable changes to this project will be documented in this file.

## [0.1.0] - 2026-12-16

### Added
- Transport-agnostic wire protocol (`docs/protocol.md`) for JSON control/telemetry and binary screen frames.
- Linux host daemon and `eframe`/`egui` desktop app (`linux/`) with system tray toggle, service On/Off switch, QR pairing, `.desktop` app scanner, Dock/Widget/Shortcut customizer, MPRIS2 + PipeWire/PulseAudio controls, and Hyprland workspace/window integration.
- USB Android Open Accessory (AOA) host and Android client (`libusb-1.0` FFI + `UsbManager`) requiring no Android Developer Options.
- Wi-Fi WebSocket transport with Avahi mDNS (`_binarydeck._tcp`) and Android `NsdManager` auto-discovery.
- Secondary screen streaming (`Extend` via Hyprland headless `BINARY-1` output, `Mirror` via `grim` / `ffmpeg x11grab`) with touch-to-cursor forwarding.
- Native Kotlin + Jetpack Compose Android app (`android/`) with landscape mode, host-controlled visibility, 3-page swipe navigation (`Widgets` -> `Controls & Dock` -> `Screen`), and a collapsible corner control button during streaming.
