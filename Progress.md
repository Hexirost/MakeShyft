# What I Did

A running log of work on MakeShyft, newest date first.

## 2026-12-28: Phase 2 started

- Generated the real project with Tauri, React, and TypeScript.
- Added a separate Rust core (`crates/core`) with its first test, and connected it to the UI through Tauri.
- Reduced debug information to keep build files small.
- Cleared the MVP's build files, keeping its code for reference.
- Added a setup check (`npm run check-setup`) for Rust, Java, the Android tools, and disk space. It caught an old `NDK_HOME` value on its first run.
- Built and opened the app on the Galaxy S22 Ultra, using the same Rust core.
- Build files for Windows and Android total about 2.5 GB.
- Added the first piece of the main database in the Rust core: SQLite, a versioned database file, and creating, reading, listing, and changing notes. All 7 tests pass.
- Added folders, tags, and custom fields to the main database. All 17 tests pass.
- Added links between notes, including finding links to missing notes. All 21 tests pass.
- Added search across titles and text, matching anywhere in a word. All 26 tests pass.
- Added the trash: restoring, permanent deletion, the 30-day limit, and deleting folders. All 31 tests pass.
- Finished the main database, and confirmed that it and SQLite build for Android. The tests have only been run on Windows.
- Added the first piece of the note databases: saved values, created only when needed, removed with their note, and checked for files without a note. All 37 tests pass.
- Started `template.md`, a prompt for having Claude build mini apps.
- Added `diagram.md`, with diagrams of the app structure, core classes, database, mini app requests, and sync.

## 2026-12-23: Environment setup

- **Attempted to update Rust** from 1.84.1, because Tauri 2.13.1 needs 1.92 or newer. The update failed partway and left the toolchain broken.
- **Uninstalled and reinstalled Rust.** Now on 1.100.1 with `clippy`, `rustfmt`, and the four Android targets.
- **Fixed the Android `NDK_HOME` environment variable.** It pointed to version 28.0.12433566, which wasn't installed. It now points to 29.0.14206865.
- **Installed Android API 37** (`platforms;android-37.0`).
- **Restarted apps** so they pick up the new `NDK_HOME`.

### Planning

- Wrote the architecture and roadmap.
- Chose Tauri 2, React, Rust, SQLite, and CodeMirror 6.
- Chose Dropbox as the source of truth, with a local database on each device.
- Gave each note its own database for its mini app.
- Chose a bottom-up build order, with an MVP first.
- Decided against backups and snapshots for now.

### MVP on Windows

- Built a test app in `MVP test` (ignored by Git).
- Counter mini app runs in the sandbox and keeps its number after a restart.
- Hostile mini app was blocked. Page rules alone let WebRTC traffic out, so added a network cutoff for the whole window.
- A frozen mini app doesn't freeze the main window.
- Token storage works through Windows Credential Manager.
- Scheduled notifications arrive with the app closed, using Windows' own scheduler.

### MVP on Android

- All MVP tests pass on a Galaxy S22 Ultra (Android 14), and the Dropbox test passes on both platforms.
- Added a watchdog that restarts the app when a mini app freezes it.
- Added a network cutoff, encrypted token storage, and scheduled notifications for Android.
- Finished Phase 1.
