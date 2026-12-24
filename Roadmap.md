# MakeShyft Roadmap

After a quick MVP to check that the ideas work, MakeShyft is built bottom-up: each phase rests on the ones before it. See [Architecture.md](Architecture.md) for the design.

```
0. Setup
1. MVP
2. Data foundation
3. Files and recovery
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
- [ ] Create the Git repo

## Phase 1: MVP

Verify that the uncertain parts can work before building on them. This is a small throwaway app in `spikes/mvp/` with a plain screen: no React, editor, or real sync.

- [ ] Counter note: runs in the sandbox and saves to its own SQLite table through the bridge
- [ ] Hostile note: tries to call Tauri directly, read the main app's page or secrets, write to another note's table, reach the internet, and freeze the app
- [ ] Token storage: save and read back a secret
- [ ] Notifications: send one now, and schedule one for when the app is closed
- [ ] Dropbox: upload and download one file, and detect a conflicting change
- [ ] Run everything on Windows, then Android

**Done when:** each item works on both platforms, or has a tested fallback recorded in the architecture.

## Phase 2: Data foundation

Build the Rust core that everything else relies on. There are no screens yet; automated tests show that it works.

- [ ] Project scaffold: Tauri, React, and the separate Rust core
- [ ] Main database: notes, fields, folders, tags, links, search, and trash
- [ ] Note databases: standard `data` table, matching check, `schema.sql`, unique row IDs, and read/write rules
- [ ] Database version upgrades

**Done when:** notes and note tables can be created, searched, changed, and restored, and one note can't write to another.

## Phase 3: Files and recovery

Turn notes into folders and back, and protect them from loss.

- [ ] Note folder format, import, and export
- [ ] Temporary safety copy before database upgrades
- [ ] Storage interface, with a local folder as the first provider

**Done when:** the database can be deleted and fully rebuilt from note folders.

## Phase 4: Sync

Keep two copies matched. Start with a local folder standing in for the cloud, since problems are easier to find without the internet involved, then connect Dropbox.

- [ ] Change tracking and deletions
- [ ] Automatic merging of text, note details, and table rows
- [ ] Conflict detection that keeps both versions
- [ ] Dropbox provider

**Done when:** two copies can be edited offline and reconnected without losing anything.

## Phase 5: Mini app engine

Let notes run code safely on top of the finished data layer, using what the MVP taught us.

- [ ] Tauri commands, sandbox, and bridge
- [ ] Read access to other notes
- [ ] Permissions
- [ ] Notifications
- [ ] Permanent versions of the counter and hostile test notes
**Done when:** the counter works, and every hostile attempt fails on Windows and Android.

## Phase 6: Desktop interface

Build the screens for everything below. This is the first phase that produces an app for daily use.

- [ ] Note list, search, folder tree, tags, fields, and trash
- [ ] CodeMirror editor with Edit / Preview
- [ ] Mini app view with Text and App tabs, code editing, templates, and an error console
- [ ] Conflict, settings, and Dropbox sign-in screens, plus sync status

**Done when:** it can be used daily on a computer, with a few mini apps that are really useful.

## Phase 7: Android app

Adapt the interface for phones. Most of the Rust code carries over.

- [ ] Phone layout and touch-friendly editing
- [ ] Sync on open, resume, after changes, and every 5 minutes while open
- [ ] Phone notifications and scheduled alerts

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
