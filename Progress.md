# What I Did

A running log of work on MakeShyft, newest date first.

## 2026-12-23: Environment setup

- **Attempted to update Rust** from 1.84.1, because Tauri 2.13.1 needs 1.92 or newer. The update failed partway and left the toolchain broken.
- **Uninstalled and reinstalled Rust.** Now on 1.100.1 with `clippy`, `rustfmt`, and the four Android targets.
- **Fixed the Android `NDK_HOME` environment variable.** It pointed to version 28.0.12433566, which wasn't installed. It now points to 29.0.14206865.
- **Installed Android API 37** (`platforms;android-37.0`).
- **Restarted apps** so they pick up the new `NDK_HOME`.
