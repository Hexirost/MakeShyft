# MakeShyft Roadmap

After a quick MVP to check that the ideas work, MakeShyft is built bottom-up: each phase rests on the ones before it. See [Architecture.md](Architecture.md) for the design.

```
0. Setup
1. MVP
2. Data foundation
3. Files and recovery, then a simple notes screen
4. Sync
5. Mini app engine
6. Desktop interface
7. Android app
8. Version 1.0
```

## Phase 0: Setup

Make the decisions that are hard to change later and get the tools ready.

- [x] Install Rust, Android API 37, and the NDK
- [x] Write the main architecture
- [x] Settle the remaining decisions
- [x] Create the Git repo

## Phase 1: MVP

Verify that the uncertain parts can work before building on them. This is a small throwaway app in `MVP test/` (ignored by Git) with a plain screen: no React, editor, or real sync.

- [x] Counter note: runs in the sandbox and saves to its own SQLite table through the bridge
- [x] Hostile note: tries to call Tauri directly, read the main app's page or secrets, write to another note's table, reach the internet, and freeze the app
- [x] Token storage: save and read back a secret
- [x] Notifications: send one now, and schedule one for when the app is closed
- [x] Dropbox: upload and download one file, and detect a conflicting change
- [x] Run everything on Windows, then Android

**Done when:** each item works on both platforms, or has a tested fallback recorded in the architecture.

Items marked **(MVP)** in later phases are there to avoid a problem this test ran into.

## Phase 2: Data foundation

Build the Rust core that everything else relies on. There are no screens yet; automated tests show that it works.

- [x] Project scaffold: Tauri, React, and the separate Rust core
- [x] **(MVP)** Setup check that reports a missing or wrong tool before building: Rust version, `NDK_HOME`, Android API 37, and free disk space
- [x] **(MVP)** Smaller build files, by keeping less debugging information. The test app's reached 13.8 GB
- [x] **(MVP)** Confirm that the Rust core builds for Android from the start, not only in Phase 7
- [x] Main database: notes, fields, folders, tags, links, search, and trash
- [ ] Note databases: standard `data` table, matching check, stored mini app files (`app_files`), `schema.sql`, unique row IDs, and read/write rules
- [ ] Database version upgrades

**Done when:** notes and note tables can be created, searched, changed, and restored, and one note can't write to another.

## Phase 3: Files and recovery

Turn notes into folders and back, and protect them from loss.

- [ ] Note folder format, import, and export
- [ ] Temporary safety copy before database upgrades
- [ ] Storage interface, with a local folder as the first provider

**Done when:** the database can be deleted and fully rebuilt from note folders.

### Simple notes screen

An early version to try before sync is built, on Windows only. It's kept basic, since Phase 6 may replace parts of it.

- [ ] Connect the app to the main database
- [ ] A list of notes, a plain text box that saves as you type, and search

**Done when:** notes can be written, found, and still be there after a restart.

## Phase 4: Sync

Keep two copies matched. Start with a local folder standing in for the cloud, since problems are easier to find without the internet involved, then connect Dropbox.

- [ ] Change tracking and deletions
- [ ] Automatic merging of text, note details, and table rows
- [ ] Conflict detection that keeps both versions
- [ ] **(MVP)** Token storage behind one interface, with a separate library for Windows and Android
- [ ] **(MVP)** Secure connections on Android, which need their own certificate setup
- [ ] Dropbox provider, including a test that an outdated upload is refused

**Done when:** two copies can be edited offline and reconnected without losing anything.

## Phase 5: Mini app engine

Let notes run code safely on top of the finished data layer, using what the MVP taught us.

- [ ] Tauri commands, sandbox, and bridge
- [ ] **(MVP)** Mini apps served through their own protocol, so each page gets its own network rules
- [ ] **(MVP)** Network cutoff for the whole window on each platform, with WebRTC removed from every page, including nested ones. No cutoff means no mini apps
- [ ] **(MVP)** Freeze protection: close the stuck mini app on Windows; restart MakeShyft on Android and say which one was stuck
- [ ] Read access to other notes
- [ ] Permissions
- [ ] **(MVP)** Notifications, using Windows' own scheduler on desktop, and MakeShyft's own list of alerts so they can be cancelled
- [ ] Permanent versions of the counter, hostile, and freeze test notes
- [ ] **(MVP)** Hostile test judged from outside the sandbox, and also run with each layer of protection turned off, so one layer can't hide a hole in the other

**Done when:** the counter works, and every hostile attempt fails on Windows and Android.

## Phase 6: Desktop interface

Build the screens for everything below. This is the first phase that produces an app for daily use.

- [ ] Note list, search, folder tree, tags, fields, and trash
- [ ] CodeMirror editor with Edit / Preview
- [ ] **(MVP)** Save as you type, since a freeze loses anything unsaved
- [ ] Mini app view with Text and App tabs, code editing, templates, and an error console
- [ ] Conflict, settings, and Dropbox sign-in screens, plus sync status

**Done when:** it can be used daily on a computer, with a few mini apps that are really useful.

## Phase 7: Android app

Adapt the interface for phones. Most of the Rust code carries over.

- [ ] Phone layout and touch-friendly editing
- [ ] Sync on open, resume, after changes, and every 5 minutes while open
- [ ] Phone notifications and scheduled alerts
- [ ] **(MVP)** Ask for "Alarms & reminders", or alerts can arrive very late
- [ ] **(MVP)** Set alerts again after the phone restarts. Not tested in the MVP
- [ ] **(MVP)** Dropbox sign-in that still works if Android closes MakeShyft while the browser is open
- [ ] **(MVP)** Turn off Android's automatic Google backup, so notes aren't copied there

**Done when:** it can be used daily on a phone, in sync with the desktop.

## Phase 8: Version 1.0

Add no big features. Make it dependable.

- [ ] Fix problems found in daily use
- [ ] Check speed, security, and that a new device can restore everything from Dropbox
- [ ] Windows installer and signed Android APK
- [ ] Short user guide

**Done when:** MakeShyft can be trusted with real notes on both devices.

## After 1.0

Optional, each added only if wanted:

- Bridge access to outside APIs, with keys stored in MakeShyft
- More storage providers
- Embedding one note inside another, and query notes
- Single-file HTML export
- JSX and TypeScript in mini apps
- iOS
- Encryption
- Snapshots (earlier versions of a note)
- Public release
