# MakeShyft Diagrams

Pictures of how MakeShyft fits together. See [Architecture.md](Architecture.md) for the full design.

The diagrams are written in Mermaid, which GitHub draws automatically.

## 1. Overall structure

Each layer talks only to the one next to it, so the core never needs to know about screens or Tauri. Solid boxes are built so far, though some only in part. Dashed boxes are planned.

```mermaid
flowchart TD
    sandbox["Mini app sandbox<br/>Isolated page inside a note"]
    ui["React UI<br/>Only a test page now"]
    commands["Tauri commands<br/>Thin layer"]

    subgraph core["Rust core"]
        notes["Notes<br/>Folders, tags, fields,<br/>links, search, trash"]
        appdata["Mini app data<br/>Values, SQL, safety rules"]
        sync["Sync engine<br/>Merging and conflicts"]
        storage["Storage interface<br/>Swappable connectors"]
    end

    main[("main.db<br/>All notes on this device")]
    notedb[("Note databases<br/>One per mini app")]
    dropbox["Dropbox<br/>Source of truth"]

    sandbox --> ui
    ui --> commands
    commands --> core
    notes --> main
    appdata --> notedb
    sync --> storage
    storage --> dropbox

    classDef planned stroke-dasharray: 5 5
    class sandbox,sync,storage,dropbox planned
```

## 2. Core classes (UML)

The Rust code as it exists now. `Database` does all the work, while the others simply hold information.

```mermaid
classDiagram
    class Database {
        +open(folder)
        +create_note(title) Note
        +note(id) Note
        +list_notes() NoteSummary[]
        +notes_in_folder(folder) NoteSummary[]
        +notes_with_tag(tag) NoteSummary[]
        +set_title(id, title)
        +set_content(id, content)
        +create_folder(path)
        +set_folder(id, folder)
        +rename_folder(from, to)
        +delete_folder(path)
        +list_folders()
        +add_tag(id, tag)
        +remove_tag(id, tag)
        +rename_tag(from, to)
        +list_tags()
        +set_field(id, name, value)
        +remove_field(id, name)
        +links_from(id) NoteSummary[]
        +links_to(id) NoteSummary[]
        +missing_links(id)
        +search(text) SearchResult[]
        +trash_note(id)
        +list_trash() NoteSummary[]
        +restore_note(id)
        +delete_note(id)
        +delete_old_trash()
        +value(id, key)
        +values(id)
        +set_value(id, key, json)
        +remove_value(id, key)
        +check_note_data()
        +run_sql(id, source, sql, values) SqlResult
    }
    class Note {
        +id: text
        +title: text
        +folder: text or none
        +content: text
        +tags: text[]
        +fields: Field[]
        +created: time
        +updated: time
        +trashed: time or none
    }
    class NoteSummary {
        +id: text
        +title: text
        +folder: text or none
        +updated: time
        +trashed: time or none
    }
    class SearchResult {
        +note: NoteSummary
        +excerpt: text
    }
    class SqlResult {
        +columns: text[]
        +rows: SqlValue[][]
        +changed: number
    }
    class Field {
        +name: text
        +value: FieldValue
    }
    class FieldValue {
        <<enumeration>>
        Text
        Number
        Date
        YesNo
    }
    Database ..> Note : loads
    Database ..> NoteSummary : lists
    Database ..> SearchResult : finds
    SearchResult "1" *-- "1" NoteSummary
    Database ..> SqlResult : runs mini app SQL
    Note "1" *-- "0..*" Field
    Field "1" *-- "1" FieldValue
```

## 3. Database tables

Each box is a table, and most connect to a note by its ID. `DELETED_NOTES` stands alone, because it only remembers the IDs of notes that no longer exist.

- **Built:** `FOLDERS`, `NOTES`, `TAGS`, `FIELDS`, `LINKS`, and `DELETED_NOTES`, all in `main.db`.
- **Built, in each note's own separate database:** `DATA`.
- **Planned:** `APP_FILES` in `main.db`.

```mermaid
erDiagram
    FOLDERS |o--o{ NOTES : contains
    NOTES ||--o{ TAGS : has
    NOTES ||--o{ FIELDS : has
    NOTES ||--o{ LINKS : "links from and to"
    NOTES ||--o{ APP_FILES : runs
    NOTES ||--o{ DATA : saves
    FOLDERS {
        text path PK
    }
    NOTES {
        integer number PK
        text id UK
        text title
        text folder
        text content
        integer created
        integer updated
        integer trashed
    }
    DELETED_NOTES {
        text id PK
        integer deleted
    }
    TAGS {
        text note_id PK, FK
        text tag PK
    }
    FIELDS {
        text note_id PK, FK
        text name PK
        text type
        any value
    }
    LINKS {
        text from_note PK, FK
        text to_note PK
    }
    APP_FILES {
        text note_id FK
        text path
        text content
    }
    DATA {
        text key PK
        json value
    }
```

`NOTES` also has a search index, `notes_search`, which SQLite keeps up to date by itself. Its `number` is only used for that index and differs between devices; everything else uses `id`.

### How fields work

All notes share one `FIELDS` table, but each field is a row, not a column. Every note can therefore have its own set of fields, and adding a new kind of field never changes the table:

| note_id | name | type | value |
|---|---|---|---|
| Kitchen remodel | budget | number | 5000 |
| Kitchen remodel | due | date | 2027-01-05 |
| Pasta recipe | servings | number | 4 |
| Pasta recipe | vegetarian | yes_no | yes |

Titles are used here to make it readable. The real table stores each note's ID.

One note can't use the same field name twice. Different notes can share names and values.

## 4. A mini app saves something (UML sequence)

Planned for Phase 5. Read it from top to bottom.

The mini app never touches a database itself. MakeShyft adds the note's ID, so a mini app can't pretend to be another note, and the Rust core checks every request.

```mermaid
sequenceDiagram
    participant App as Mini app
    participant UI as MakeShyft UI
    participant Core as Rust core
    participant DB as Note database
    App->>UI: Save budget = 200
    UI->>Core: Same request, plus the note ID
    Core->>Core: Is this allowed?
    Core->>DB: Write the value
    DB-->>Core: Written
    Core-->>UI: Saved
    UI-->>App: Saved
```

## 5. Syncing a change

Planned for Phase 4. The user only gets involved when both devices changed the same part of a note.

```mermaid
flowchart TD
    saved["Change saved on this device<br/>Works offline too"]
    upload["Try to upload to Dropbox<br/>Names the version it changed"]
    other{"Did another device<br/>change it?"}
    synced["Synced"]
    merge["Merge both versions<br/>Uses the last synced copy"]
    same{"Same part<br/>changed on both?"}
    choose["User chooses what to keep<br/>Both kept until then"]

    saved --> upload --> other
    other -->|No| synced
    other -->|Yes| merge --> same
    same -->|No| upload
    same -->|Yes| choose --> upload
```

Diagrams 4 and 5 are simplified. They leave out deleted notes, permissions, and frozen mini apps, which will be drawn in more detail in their own phases.
