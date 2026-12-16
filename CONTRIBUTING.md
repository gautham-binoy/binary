# Contributing to Binary

Thank you for your interest in contributing to **Binary**!

## Development Setup

### Linux Host (`linux/`)

- Rust toolchain (`rustc` + `cargo`, edition 2024)
- Native dev libraries: `libusb-1.0`, `gtk3`, `libayatana-appindicator3`, `libxdo`, `pkg-config`

Run checks and tests:

```bash
cd linux
cargo fmt --check
cargo clippy --all-targets
cargo test
```

### Android Companion (`android/`)

- JDK 17+
- Android SDK 35 (`ANDROID_HOME` or `android/local.properties` with `sdk.dir=...`)

Build debug APK:

```bash
cd android
./gradlew assembleDebug
```

## Protocol Changes

If you add or modify messages in `linux/src/protocol.rs` or `android/app/src/main/java/com/binary/deck/model/Protocol.kt`:

1. Keep both implementations strictly aligned.
2. Add unit tests for serialization/framing in `linux/src/protocol.rs`.
3. Update `docs/protocol.md`.

## Pull Request Guidelines

- Keep PRs focused on a single feature or bug fix.
- Verify `cargo fmt --check`, `cargo test`, and `./gradlew assembleDebug` pass locally before opening a PR.
- Document any new Linux system dependencies or Android permissions in `README.md`.
