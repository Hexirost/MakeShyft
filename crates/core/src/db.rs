use std::{
    fs,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, TransactionBehavior};

use crate::{Error, Result};

const VERSION: i32 = 1;

const SCHEMA: &str = "
    CREATE TABLE folders (
        path TEXT PRIMARY KEY NOT NULL COLLATE NOCASE
    ) STRICT;

    CREATE TABLE notes (
        number  INTEGER PRIMARY KEY,
        id      TEXT NOT NULL UNIQUE,
        title   TEXT NOT NULL,
        folder  TEXT COLLATE NOCASE,
        content TEXT NOT NULL,
        created INTEGER NOT NULL,
        updated INTEGER NOT NULL,
        trashed INTEGER
    ) STRICT;

    CREATE TABLE deleted_notes (
        id      TEXT PRIMARY KEY NOT NULL,
        deleted INTEGER NOT NULL
    ) STRICT;

    CREATE TABLE tags (
        note_id TEXT NOT NULL REFERENCES notes (id) ON DELETE CASCADE,
        tag     TEXT NOT NULL COLLATE NOCASE,
        PRIMARY KEY (note_id, tag)
    ) STRICT;

    CREATE TABLE fields (
        note_id TEXT NOT NULL REFERENCES notes (id) ON DELETE CASCADE,
        name    TEXT NOT NULL COLLATE NOCASE,
        type    TEXT NOT NULL CHECK (type IN ('text', 'number', 'date', 'yes_no')),
        value   ANY NOT NULL,
        PRIMARY KEY (note_id, name)
    ) STRICT;

    CREATE TABLE links (
        from_note TEXT NOT NULL REFERENCES notes (id) ON DELETE CASCADE,
        to_note   TEXT NOT NULL,
        PRIMARY KEY (from_note, to_note)
    ) STRICT;

    CREATE INDEX links_to_note ON links (to_note);

    CREATE VIRTUAL TABLE notes_search USING fts5 (
        title,
        content,
        content = 'notes',
        content_rowid = 'number',
        tokenize = 'trigram remove_diacritics 1'
    );

    CREATE TRIGGER notes_search_add AFTER INSERT ON notes BEGIN
        INSERT INTO notes_search (rowid, title, content)
        VALUES (new.number, new.title, new.content);
    END;

    CREATE TRIGGER notes_search_remove AFTER DELETE ON notes BEGIN
        INSERT INTO notes_search (notes_search, rowid, title, content)
        VALUES ('delete', old.number, old.title, old.content);
    END;

    CREATE TRIGGER notes_search_change AFTER UPDATE OF title, content ON notes BEGIN
        INSERT INTO notes_search (notes_search, rowid, title, content)
        VALUES ('delete', old.number, old.title, old.content);
        INSERT INTO notes_search (rowid, title, content)
        VALUES (new.number, new.title, new.content);
    END;
";

pub struct Database {
    pub(crate) conn: Connection,
    pub(crate) folder: PathBuf,
}

impl Database {
    pub fn open(folder: &Path) -> Result<Self> {
        fs::create_dir_all(folder.join("notes"))?;
        Self::set_up(Connection::open(folder.join("main.db"))?, folder.to_owned())
    }

    #[cfg(test)]
    pub(crate) fn open_in_memory() -> Self {
        Self::set_up(Connection::open_in_memory().unwrap(), PathBuf::new()).unwrap()
    }

    fn set_up(mut conn: Connection, folder: PathBuf) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", true)?;
        set_up_tables(&mut conn, VERSION, SCHEMA)?;
        Ok(Self { conn, folder })
    }
}

pub(crate) fn set_up_tables(conn: &mut Connection, version: i32, schema: &str) -> Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let found: i32 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if found > version {
        return Err(Error::DatabaseTooNew { found, supported: version });
    }
    if found == 0 {
        tx.execute_batch(schema)?;
        tx.pragma_update(None, "user_version", version)?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_survive_reopening() {
        let folder = tempfile::tempdir().unwrap();

        let db = Database::open(folder.path()).unwrap();
        let note = db.create_note("Groceries").unwrap();
        drop(db);

        let db = Database::open(folder.path()).unwrap();
        assert_eq!(db.note(&note.id).unwrap(), note);
    }

    #[test]
    fn refuses_a_newer_database() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", VERSION + 1).unwrap();

        assert!(matches!(
            Database::set_up(conn, PathBuf::new()),
            Err(Error::DatabaseTooNew { .. })
        ));
    }
}
