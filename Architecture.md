# MakeShyft Architecture

Status: the MVP has passed on Windows and Android. The real app is in Phase 2 (data foundation). Items under [Open questions](#open-questions) are not settled.

## What it is

A note-taking app where every note is a self-contained folder that can also run its own small web app or script. Notes sync between devices through a swappable cloud storage provider.

It is a personal tool for now, and might be released publicly later.

## Goals

- Notes are modular and self-contained.
- Adding a mini web app or script to a note takes little effort and no build step.
- Works offline and syncs between devices.
- Storage, privacy, and recovery features are modular, so they can be swapped or added later.

## Platforms

| Platform | Plan |
|---|---|
| Windows | First |
| Android | First, alongside Windows |
| Other desktops | Supported by Tauri; not scheduled |
| iOS | Skipped for now, but the design should allow it without major refactoring |

## Tech stack

| Part | Choice |
|---|---|
| App ID | `io.github.hexirost.makeshyft` (permanent; don't change it) |
| App shell | Tauri 2 |
| UI | React, TypeScript 6, Vite |
| Editor | CodeMirror 6 |
| Core logic | Rust |
| Local database | SQLite |
| First cloud provider | Dropbox, through its HTTP API |

## Overview

```
UI (React + TypeScript)
  └─ Note sandbox (iframe + postMessage bridge)
Tauri commands (thin layer)
Rust core (no Tauri dependency)
  ├─ Notes: content, fields, search
  ├─ Database: local SQLite working copy, access rules for note SQL
  ├─ Sync engine: converts database <-> note folders; merging, deletions
  └─ Storage interface
       ├─ Local folder (first)
       ├─ Dropbox
       └─ WebDAV, S3, Google Drive... (later)
```

Planned project layout:

```
MakeShyft/
  src/                  # UI: note list, editor, sandbox host + bridge
  src-tauri/            # thin Tauri commands only
  crates/core/          # notes, storage, sync; no Tauri dependency
  examples/
    counter/            # normal note that saves its state
    hostile/            # note that tries to break out of the sandbox
```

## Notes

On each device, notes live in the database (see [Database](#database)). In the cloud, and when exported, each note is a self-contained folder:

```
notes/<uuid>/
  note.json      # title, folder, tags, custom fields, timestamps, format version, bridge version, requested permissions, file hashes
  content.md
  app/           # optional HTML, JS, CSS, and schema.sql for the note's tables
  data/          # rows from the note's tables, one JSON file per table
  assets/        # images and other large files
```

- Notes are identified by a stable UUID, not their title, so renaming doesn't break links. Two notes can have the same title.
- `note.json` includes a format version from the start so the note format can change safely. This is separate from the versions in a note's own `schema.sql`.
- Mini apps are plain HTML/JS/CSS, plus a few libraries bundled with MakeShyft. Node scripts, npm installs, and local servers are not supported, because they won't realistically work on phones. A library's browser-ready file can be placed in the note's `app/` folder.

### Organizing notes

Notes can be organized with both folders and tags, and can link to each other. The folder is where a note lives; tags are what it's about.

- A note is in one folder at most, and can have any number of tags. Notes without a folder appear in an Inbox.
- A folder is only a label saved with the note, such as `Work/Projects`. Stored note folders stay side by side under `notes/`, so moving a note never moves its files.
- If two devices move the same note to different folders, it's a conflict and the user picks one.
- Renaming a folder or tag updates every note that uses it.
- Capitals don't matter: `Work` and `work` are the same folder or tag, shown with the spelling used first.
- Renaming a folder also renames the folders inside it. Renaming it to a folder that already exists is refused.
- Renaming a tag to one that already exists merges the two.
- Deleting a folder asks first, then moves its notes and those in its subfolders to the trash.
- Empty folders need to be stored separately, or they would disappear.

### Links between notes

A link is an ordinary Markdown link that holds the other note's ID, such as `[the budget](note:<uuid>)`.

- Renaming a note never breaks links to it.
- If the words are left blank, as in `[](note:<uuid>)`, MakeShyft shows the note's current title. The editor leaves them blank by default. If the user writes their own words, those are always shown.
- The text is the only place links are kept. The `links` table is a lookup list, rebuilt each time a note's text is saved, so it doesn't sync.
- Deleting a note never edits other notes. Links to it stay in their text, and MakeShyft marks them as missing. A link to a note that hasn't synced to this device yet is also missing until it arrives.

### Deleting notes

Deleted notes go to the trash for 30 days, then are permanently deleted. The number of days could become a setting later.

- Trashing a note syncs to every device. Its text, mini app, and data stay intact.
- Notes in the trash don't appear in lists, folders, tags, or search. A link to one still works, marked as being in the trash.
- The user can restore a note to its original folder, or permanently delete it early. If the folder was deleted, restoring the note creates it again.
- Notes past 30 days are permanently deleted when MakeShyft opens.
- While a note is in the trash, its mini app doesn't run and its scheduled alerts are cancelled.
- Permanent deletion removes the note's folder and database but leaves a small deletion marker, so an offline device doesn't bring the note back.
- If one device deletes a note while another edits it, it's a conflict and the user chooses whether to keep it.

## Editor

CodeMirror 6 edits both `content.md` and mini app code. It saves exactly what was typed.

- It saves as the user types, because a frozen mini app can force a restart, which loses anything unsaved.
- Notes have an Edit / Preview toggle, side by side on wide screens. A separate renderer turns the Markdown into the preview.
- The preview must not run raw HTML or scripts found in the Markdown, because it is displayed outside the sandbox. Only `app/` code runs, and only in the sandbox.
- Live preview (hiding symbols while typing, like Obsidian) or a Word-style editor could be added later without changing how notes are stored.

## Showing mini apps

A note with a mini app has a Text tab and an App tab, and remembers which one opens first. Notes without an app show only their text.

The mini app view is a self-contained UI component that doesn't depend on the tabs, so it can later be placed side by side with the text or inside it.

## Source of truth

There is one source of truth: the note folders in Dropbox (or whichever storage provider is connected).

Each device's SQLite databases are a **working copy** of those folders. The editor and mini apps read and write there, so MakeShyft is fast and works offline. Changes are then synced to Dropbox, and a device can rebuild its databases from Dropbox at any time.

| Stored in Dropbox, whole notes | Stays on each device |
|---|---|
| Title, folder, tags, and custom fields | Permission approvals |
| Text | Alerts |
| Mini app code | Dropbox token and API keys |
| Mini app data | Sync progress and last synced copies |
| Images and other files | |

- If a device has changes that haven't synced yet, Dropbox doesn't simply overwrite them. They're merged, and the result becomes the new version in Dropbox.
- If no storage provider is connected, the device's own databases are the only copy.

SQLite files are **never synced**. Syncing a live SQLite file through a service like Dropbox risks conflicted copies, lost writes, and corruption. The sync engine converts between the database and the note folders instead.

### No backups or snapshots

MakeShyft doesn't make backups or keep earlier versions of notes for now. Dropbox and every synced device already hold a copy, and the trash covers deleted notes.

- **Accepted risk:** sync copies mistakes too. If a bad edit, merge, or mini app damages a note, the only way back is Dropbox's own version history, by hand and one file at a time.
- Edits that haven't synced yet exist only on that device. MakeShyft shows when a note hasn't synced, and warns that nothing is protected if no storage provider is connected.
- Before upgrading a database to a new version, MakeShyft keeps a temporary copy in case the upgrade fails.
- The user can export all notes at any time.
- Android's automatic Google backup is turned off, so notes aren't copied there.

## Database

Where things are stored on each device:

| Place | Holds | Mini app access |
|---|---|---|
| `main.db` | All notes, tags, fields, and mini app code | Read only |
| `notes/<id>.db` | One note's app data | Its own: read and write. Others: read only |
| `private.db` | Sync progress, last synced copies, permission approvals, and this device's alerts | Never |
| The system's secure storage | Dropbox token, and API keys later | Never |
| `unmatched/` folder | Note databases that don't belong to any note | Never |
| `assets/` folder | Images and other large files | Its own note's: view only. Others: never |

Saving a change and marking the note as changed must survive a crash together, so an edit is never saved but forgotten by sync.

**Main database,** managed only by MakeShyft:

```
notes      id, title, folder, content, created, updated, trashed
tags       note_id, tag
fields     note_id, name, type, value    # e.g. status = "done", due = 2027-01-05
links      from_note, to_note
app_files  note_id, path, content        # mini app HTML, JS, CSS, schema.sql
folders    path                          # so empty folders are kept
deleted_notes  id, deleted               # markers for permanently deleted notes
```

A custom field's type is text, number, date, or yes/no. A note can't have two fields with the same name; setting one again replaces its value. Different notes can use the same names and values.

Custom fields allow queries such as "all notes where status is active, sorted by due date".

**Search** covers titles and text, using SQLite's built-in full-text index (FTS5).

- It finds text anywhere in a word, so `book` finds "notebook". Capitals and accents don't matter.
- A note must contain every word searched for. Words under three letters are ignored, unless the whole search is that short; then only titles are checked.
- Title matches come first, and results stop at 50.
- SQLite updates the index itself whenever a note changes. The index stays on the device and is never synced. It's about three times the size of the text it covers.
- Typos aren't forgiven. That could be added later for searches that find nothing.

**Note databases:** every note also has its own small SQLite database on each device, linked to its row in `notes` by the note's ID. This keeps notes self-contained and lets two notes use the same table name.

Every note database has a standard `data` table for simple named values, so small mini apps need no setup:

```
data     key, value      # e.g. "budget" = 200; values are JSON
```

- **No duplicates:** the title, folder, text, tags, and fields are stored only in the main database, and mini app data only in the note's database. Nothing is copied into both, so they can't disagree.
- **Matching check:** at startup, MakeShyft checks that every note database belongs to a note. One without a matching note is moved to an `unmatched/` folder and reported, never silently deleted. If its note was permanently deleted but the app closed before removing the file, the check removes it.
- **Extra tables:** a note that needs more declares them in `app/schema.sql`, using numbered versions. Every device runs the same file, so tables match everywhere. Tables can't be created or changed at runtime.
- **Row IDs:** every extra table needs a text `id` primary key holding a unique ID generated by MakeShyft. Counting IDs (1, 2, 3...) would clash when two offline devices both add a row. The `data` table uses `key` instead, so the same key on two devices is the same value and merges or conflicts normally.
- **Using SQL:** mini apps send SQL through the bridge, and Rust runs it. Each request is one command, run on one database: the note's own, `main.db`, or another note's.
- **One database per note:** a note can have many tables but only one database. MakeShyft creates the file the first time it's needed, so text-only notes don't leave empty files. It names the file by the note's UUID, and removes it when the note is permanently deleted. Mini apps can't create databases.
- **Access:** a note's mini app can read and write its own tables, and read other notes, their fields, and their tables. It can't write anywhere else, including its own note's text and fields. Only the user changes those.
- **Enforcement:** other databases are opened read-only, and SQLite's authorizer checks every statement. Commands such as `ATTACH`, `PRAGMA`, and loading extensions are refused, and slow queries are stopped after a time limit. Anything not specifically allowed is refused.
- **Limits:** each command can run for 2 seconds, return about 10 MB, and be 10,000 characters long. A single value can be 1 MB, and each mini app can save 100 MB. SQLite only checks the time between steps, so one very heavy text operation can run longer. The bridge should therefore run SQL in the background.
- **Never readable by notes:** storage tokens, API keys, sync state, and permission approvals. These aren't kept in any database notes can reach.

## Storage interface

Every provider implements the same small interface:

```
list_changes(cursor)                    -> changes + new cursor
read(path)                              -> bytes + revision
write(path, bytes, expected_revision)   -> new revision | Conflict
delete(path, expected_revision)
```

- Each provider is a small connector behind this interface. Dropbox is the only cloud connector planned for now, and everything specific to it, including sign-in, stays inside it.
- The local folder connector is built first, for testing and to prove the design isn't tied to Dropbox.
- A revision is an opaque string. Dropbox has `rev`; WebDAV and S3 have ETags.
- Each provider declares what it supports, since some have weaker conflict checks.
- Merging, conflict handling, and any encryption live in the sync engine, so every provider gets them.

## Sync

- **Per file:** cloud services sync files, not whole folders. `note.json` is uploaded last and lists the other files with their hashes. A device applies a note only once everything matches, so it never uses a half-uploaded note.
- **Unfinished uploads:** if a device stops partway through, it resumes next time it syncs. Meanwhile, other devices keep their last complete version and can still edit it. If one of them syncs an edit first, it merges the files already uploaded like any other change.
- **Merging:** changes merge automatically unless they conflict. See [Merging and conflicts](#merging-and-conflicts).
- **Deletions:** recorded with a marker, so an offline device doesn't bring deleted notes back.
- **Timing:** MakeShyft syncs when it opens or resumes, shortly after a change is saved, and every 5 minutes while it's open. It doesn't sync while closed.

### Merging and conflicts

When two devices change the same note, MakeShyft merges automatically where it safely can, and asks the user only about real conflicts.

| What changed on both devices | Result |
|---|---|
| Different files in the note | Merged automatically |
| Different parts of the same text file (`content.md`, app code) | Merged automatically |
| The same or touching lines of a text file | Conflict: the user resolves it |
| `app/schema.sql` | Conflict: the user picks a version, because merging table definitions line by line could break the tables |
| `note.json` | Merged field by field; conflict only if the same field was set to different values. File hashes and timestamps are recalculated, never treated as conflicts |
| Different rows of a note's table, or different columns of the same row | Merged automatically |
| The same column of the same row | Conflict: the user picks a value |
| The same image or other binary file | Conflict: the user picks a version |
| One device edited a file or row, the other deleted it | Conflict: the user picks |

- Each device keeps the last synced version of every text file, `note.json`, and table. Comparing both sides against it (a three-way merge) shows what each device changed.
- Both versions are kept until the user resolves a conflict, so nothing is lost.
- `data/` files are merged by row and column, never by line, because merging lines could corrupt them.
- A merge can still break a table's own rules, such as a `UNIQUE` column. Those rows are treated as conflicts.
- Each table syncs as one file, which suits thousands of small rows but not huge datasets.

### Version mismatches

Devices may run different versions of MakeShyft. An older version can still edit notes saved by a newer one.

- An older version must keep any fields, files, or columns it doesn't recognize and sync them back unchanged, never drop them.
- New versions should add to the note format rather than change or remove what's there.
- If a format change ever makes safe editing impossible, the new version marks those notes as needing an update, and older versions don't edit them.

### Dropbox

- Use the HTTP API on every platform, including desktop, so there is one sync engine.
- Sign in using OAuth with PKCE, with app-folder access only.

## Sandbox and security

Scripts in notes are treated as untrusted. Without isolation, a note could change other notes, steal the Dropbox token, or call native APIs.

- Notes run in an iframe with `sandbox="allow-scripts"`. **Never add `allow-same-origin`.**
- `localStorage` and IndexedDB are therefore unavailable. Notes save through a `postMessage` bridge into their own tables, which also makes their state sync.
- A mini app can read other notes but can write only to its own note's tables, not to any note's text or fields.
- Reading other notes plus outside access would let a script send out every note. If API access is added, a note with it loses read access to other notes unless the user approves both.
- Notes have no access to the user's files.
- Direct network access is blocked in two layers: a content security policy on each mini app page, and a network cutoff for the whole app window, with WebRTC removed. The policy alone isn't enough, because WebRTC ignores it. Each platform needs its own cutoff, and mini apps don't run on a device that doesn't support one. If notes need outside APIs later, approved requests go through the bridge and Rust, with permission per note.
- API keys are stored in MakeShyft, not in notes. Rust adds them to requests, so note code never sees them.
- Storage tokens stay in Rust, in the platform's secure storage, and are never exposed to the UI. This uses `keyring` on Windows and `android-native-keyring-store` on Android.
- Tauri commands stay few and narrow.

**Tested:** the MVP confirmed that the iframe sandbox holds on Windows and Android. Tauri's documentation gives a warning about iframes on Linux too, so it needs the same test before being supported.

### Frozen mini apps

- **Windows:** a stuck mini app doesn't affect the main window, so it can be closed by itself.
- **Android:** a mini app shares a process with the main window, so a stuck one freezes both. A watchdog restarts MakeShyft after 5 seconds without a response, says which mini app was stuck, and doesn't reopen it.

### Bridge versions

The bridge is the set of commands mini apps use to talk to MakeShyft. Each note with a mini app records the bridge version it was written for, such as `"bridge": 1` in `note.json`.

- Adding a command doesn't change the version. Changing or removing one does.
- Older versions keep working, so existing mini apps don't break.

### Permissions

Abilities such as notifications, and later outside APIs, need the user's approval for each note.

- `note.json` lists only what a note requests, never what has been allowed.
- Approvals are saved on each device and never synced, so an imported or synced note can't approve itself. The user can also allow something on one device and not another.
- Approvals are kept where mini apps can't change them.
- If a note later requests something new, MakeShyft asks again.

## Notifications

Mini apps can send notifications and schedule alerts through the bridge, with permission per note. No background service is planned.

- Notifications and alerts belong to the device that creates them. The phone app creates phone alerts, and the desktop app creates desktop alerts. One device can't schedule an alert on another.
- Alerts are never synced, so they don't depend on sync timing. They're kept in `private.db`, which is also how MakeShyft knows what to cancel.
- The bridge tells a mini app whether it's running on a phone or a desktop, so it can choose where to offer alerts.
- Scheduled alerts arrive even when MakeShyft is closed. Windows uses its own scheduler, because Tauri's notification plugin can't schedule on desktop. Android uses the plugin.
- On Android, alerts are only on time if the user allows "Alarms & reminders". Without it, they can be late by up to about 75% of the wait.

## Keeping iOS possible

- Keep logic in the Rust core, with only thin Tauri commands on top.
- Avoid sidecar processes, bundled Node, and hardcoded paths.
- Trigger sync from events, since iOS heavily limits background work.
- Put token storage behind an interface.

iOS builds will also need a Mac or cloud CI.

## Build order

An MVP first verifies that the uncertain parts work, then everything is built bottom-up. See [Roadmap.md](Roadmap.md) for the phases.

## Not planned for now

- CRDTs or live collaboration
- End-to-end encryption
- Sharing notes
- A plugin or mini app marketplace
- iOS

## Ideas for later

Mostly inspired by TiddlyWiki:

- **Transclusion:** embed one note, or its running app, inside another.
- **Query notes:** a note that shows, for example, all notes tagged X.
- **Single-file export:** turn a note into one standalone HTML file.

The first two fit the current design, since notes can already read other notes.

## Open questions

- Is the name MakeShyft free to use, if the app goes public?
