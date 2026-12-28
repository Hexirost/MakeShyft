use std::{fs, path::PathBuf};

use rusqlite::{Connection, OptionalExtension};
use uuid::Uuid;

use crate::{Database, Error, Result, db::set_up_tables, notes::now};

pub(crate) const VERSION: i32 = 1;

pub(crate) const SCHEMA: &str = "
    CREATE TABLE data (
        key   TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL CHECK (json_valid(value))
    ) STRICT;
";

impl Database {
    pub fn value(&self, id: &str, key: &str) -> Result<Option<String>> {
        if !self.has_note_data(id)? {
            return Ok(None);
        }
        let value = self
            .open_note_data(id)?
            .query_row("SELECT value FROM data WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(value)
    }

    pub fn values(&self, id: &str) -> Result<Vec<(String, String)>> {
        if !self.has_note_data(id)? {
            return Ok(Vec::new());
        }
        let conn = self.open_note_data(id)?;
        let mut statement = conn.prepare("SELECT key, value FROM data ORDER BY key")?;
        let values = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(values)
    }

    pub fn set_value(&self, id: &str, key: &str, json: &str) -> Result<()> {
        let valid: bool = self
            .conn
            .query_row("SELECT json_valid(?1)", [json], |row| row.get(0))?;
        if !valid {
            return Err(Error::Invalid("saved values must be valid JSON"));
        }
        self.open_note_data(id)?.execute(
            "INSERT INTO data (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [key, json],
        )?;
        Ok(())
    }

    pub fn remove_value(&self, id: &str, key: &str) -> Result<()> {
        if self.has_note_data(id)? {
            self.open_note_data(id)?
                .execute("DELETE FROM data WHERE key = ?1", [key])?;
        }
        Ok(())
    }

    pub fn check_note_data(&self) -> Result<Vec<String>> {
        let mut unmatched = Vec::new();
        for entry in fs::read_dir(self.folder.join("notes"))? {
            let path = entry?.path();
            if path.extension().is_none_or(|extension| extension != "db") {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|name| name.to_str()) else {
                continue;
            };
            if self.is_listed("notes", id)? {
                continue;
            }
            if self.is_listed("deleted_notes", id)? {
                self.remove_note_data(id);
                continue;
            }
            let aside = self.folder.join("unmatched");
            fs::create_dir_all(&aside)?;
            let moved = aside.join(format!("{id}-{}.db", now()));
            let journal = path.with_extension("db-journal");
            if journal.exists() {
                fs::rename(journal, moved.with_extension("db-journal"))?;
            }
            fs::rename(&path, moved)?;
            unmatched.push(id.to_owned());
        }
        Ok(unmatched)
    }

    pub(crate) fn remove_note_data(&self, id: &str) {
        if let Ok(path) = self.note_data_path(id) {
            let _ = fs::remove_file(path.with_extension("db-journal"));
            let _ = fs::remove_file(path);
        }
    }

    pub(crate) fn has_note_data(&self, id: &str) -> Result<bool> {
        self.check_note(id)?;
        Ok(self.note_data_path(id)?.exists())
    }

    pub(crate) fn open_note_data(&self, id: &str) -> Result<Connection> {
        self.check_note(id)?;
        let mut conn = Connection::open(self.note_data_path(id)?)?;
        set_up_tables(&mut conn, VERSION, SCHEMA)?;
        Ok(conn)
    }

    pub(crate) fn note_data_path(&self, id: &str) -> Result<PathBuf> {
        let id = Uuid::parse_str(id).map_err(|_| Error::NoteNotFound(id.to_owned()))?;
        Ok(self.folder.join("notes").join(format!("{id}.db")))
    }

    fn is_listed(&self, table: &str, id: &str) -> Result<bool> {
        let found = self
            .conn
            .prepare(&format!("SELECT 1 FROM {table} WHERE id = ?1"))?
            .exists([id])?;
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_survive_reopening() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path()).unwrap();
        let note = db.create_note("Budget").unwrap();
        db.set_value(&note.id, "budget", "100").unwrap();
        db.set_value(&note.id, "budget", "200").unwrap();
        db.set_value(&note.id, "items", r#"["milk", "eggs"]"#).unwrap();
        drop(db);

        let db = Database::open(folder.path()).unwrap();
        assert_eq!(db.value(&note.id, "budget").unwrap().as_deref(), Some("200"));
        assert_eq!(db.values(&note.id).unwrap().len(), 2);

        db.remove_value(&note.id, "budget").unwrap();
        assert_eq!(db.value(&note.id, "budget").unwrap(), None);
    }

    #[test]
    fn the_file_is_created_only_when_needed() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path()).unwrap();
        let note = db.create_note("A").unwrap();

        assert_eq!(db.value(&note.id, "x").unwrap(), None);
        assert!(db.values(&note.id).unwrap().is_empty());
        db.remove_value(&note.id, "x").unwrap();
        assert!(!db.has_note_data(&note.id).unwrap());

        db.set_value(&note.id, "x", "1").unwrap();
        assert!(db.has_note_data(&note.id).unwrap());
    }

    #[test]
    fn each_note_has_its_own_values() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path()).unwrap();
        let a = db.create_note("A").unwrap();
        let b = db.create_note("B").unwrap();
        db.set_value(&a.id, "count", "1").unwrap();
        db.set_value(&b.id, "count", "2").unwrap();

        assert_eq!(db.value(&a.id, "count").unwrap().as_deref(), Some("1"));
        assert_eq!(db.value(&b.id, "count").unwrap().as_deref(), Some("2"));
        assert!(matches!(
            db.set_value(&a.id, "count", "not json"),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            db.set_value("../main", "count", "1"),
            Err(Error::NoteNotFound(_))
        ));
    }

    #[test]
    fn permanent_deletion_removes_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let mut db = Database::open(folder.path()).unwrap();
        let now_deleted = db.create_note("A").unwrap();
        let expired = db.create_note("B").unwrap();
        for note in [&now_deleted, &expired] {
            db.set_value(&note.id, "x", "1").unwrap();
            db.trash_note(&note.id).unwrap();
        }
        assert!(db.has_note_data(&now_deleted.id).unwrap());

        db.delete_note(&now_deleted.id).unwrap();
        db.conn.execute("UPDATE notes SET trashed = 1", []).unwrap();
        db.delete_old_trash().unwrap();

        for note in [&now_deleted, &expired] {
            assert!(!db.note_data_path(&note.id).unwrap().exists());
        }
    }

    #[test]
    fn unmatched_files_are_set_aside() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path()).unwrap();
        let kept = db.create_note("Kept").unwrap();
        let lost = db.create_note("Lost").unwrap();
        db.set_value(&kept.id, "x", "1").unwrap();
        db.set_value(&lost.id, "x", "1").unwrap();
        db.conn
            .execute("DELETE FROM notes WHERE id = ?1", [&lost.id])
            .unwrap();

        assert_eq!(db.check_note_data().unwrap(), [lost.id.clone()]);

        assert!(db.has_note_data(&kept.id).unwrap());
        assert!(!db.note_data_path(&lost.id).unwrap().exists());
        let aside = fs::read_dir(folder.path().join("unmatched")).unwrap();
        assert_eq!(aside.count(), 1);
        assert!(db.check_note_data().unwrap().is_empty());
    }

    #[test]
    fn an_interrupted_deletion_is_finished() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path()).unwrap();
        let note = db.create_note("A").unwrap();
        db.set_value(&note.id, "x", "1").unwrap();
        db.conn
            .execute("INSERT INTO deleted_notes VALUES (?1, 1)", [&note.id])
            .unwrap();
        db.conn
            .execute("DELETE FROM notes WHERE id = ?1", [&note.id])
            .unwrap();

        assert!(db.check_note_data().unwrap().is_empty());

        assert!(!db.note_data_path(&note.id).unwrap().exists());
        assert!(!folder.path().join("unmatched").exists());
    }
}
