use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, Params, params};
use uuid::Uuid;

use crate::{Database, Error, Field, Result, fields::fields_of, links::save_links, tags::tags_of};

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub folder: Option<String>,
    pub content: String,
    pub tags: Vec<String>,
    pub fields: Vec<Field>,
    pub created: i64,
    pub updated: i64,
    pub trashed: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteSummary {
    pub id: String,
    pub title: String,
    pub folder: Option<String>,
    pub updated: i64,
    pub trashed: Option<i64>,
}

impl Database {
    pub fn create_note(&self, title: &str) -> Result<Note> {
        let now = now();
        let note = Note {
            id: Uuid::new_v4().to_string(),
            title: title.to_owned(),
            folder: None,
            content: String::new(),
            tags: Vec::new(),
            fields: Vec::new(),
            created: now,
            updated: now,
            trashed: None,
        };
        self.conn.execute(
            "INSERT INTO notes (id, title, content, created, updated)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![note.id, note.title, note.content, note.created, note.updated],
        )?;
        Ok(note)
    }

    pub fn note(&self, id: &str) -> Result<Note> {
        let mut note = self
            .conn
            .query_row(
                "SELECT id, title, folder, content, created, updated, trashed
                 FROM notes WHERE id = ?1",
                [id],
                |row| {
                    Ok(Note {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        folder: row.get(2)?,
                        content: row.get(3)?,
                        tags: Vec::new(),
                        fields: Vec::new(),
                        created: row.get(4)?,
                        updated: row.get(5)?,
                        trashed: row.get(6)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| Error::NoteNotFound(id.to_owned()))?;
        note.tags = tags_of(&self.conn, id)?;
        note.fields = fields_of(&self.conn, id)?;
        Ok(note)
    }

    pub fn list_notes(&self) -> Result<Vec<NoteSummary>> {
        self.summaries("WHERE trashed IS NULL", [])
    }

    pub fn notes_in_folder(&self, folder: Option<&str>) -> Result<Vec<NoteSummary>> {
        self.summaries("WHERE trashed IS NULL AND folder IS ?1", [folder])
    }

    pub fn notes_with_tag(&self, tag: &str) -> Result<Vec<NoteSummary>> {
        self.summaries(
            "WHERE trashed IS NULL AND id IN (SELECT note_id FROM tags WHERE tag = ?1)",
            [tag],
        )
    }

    pub(crate) fn summaries(&self, filter: &str, values: impl Params) -> Result<Vec<NoteSummary>> {
        let mut statement = self.conn.prepare(&format!(
            "SELECT id, title, folder, updated, trashed FROM notes {filter}
             ORDER BY trashed DESC, updated DESC, id"
        ))?;
        let notes = statement
            .query_map(values, |row| {
                Ok(NoteSummary {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    folder: row.get(2)?,
                    updated: row.get(3)?,
                    trashed: row.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(notes)
    }

    pub(crate) fn check_note(&self, id: &str) -> Result<()> {
        let found = self
            .conn
            .prepare("SELECT 1 FROM notes WHERE id = ?1")?
            .exists([id])?;
        must_exist(id, usize::from(found))
    }

    pub fn set_title(&self, id: &str, title: &str) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE notes SET title = ?2, updated = ?3 WHERE id = ?1",
            params![id, title, now()],
        )?;
        must_exist(id, changed)
    }

    pub fn set_content(&mut self, id: &str, content: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "UPDATE notes SET content = ?2, updated = ?3 WHERE id = ?1",
            params![id, content, now()],
        )?;
        must_exist(id, changed)?;
        save_links(&tx, id, content)?;
        tx.commit()?;
        Ok(())
    }
}

pub(crate) fn must_exist(id: &str, changed: usize) -> Result<()> {
    if changed == 0 {
        return Err(Error::NoteNotFound(id.to_owned()));
    }
    Ok(())
}

pub(crate) fn touch(conn: &Connection, id: &str) -> Result<()> {
    let changed = conn.execute(
        "UPDATE notes SET updated = ?2 WHERE id = ?1",
        params![id, now()],
    )?;
    must_exist(id, changed)
}

pub(crate) fn clean_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("a name can't be empty"));
    }
    Ok(name)
}

pub(crate) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is set before 1970")
        .as_millis() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_reads_a_note() {
        let db = Database::open_in_memory();
        let note = db.create_note("Groceries").unwrap();

        assert_eq!(note.title, "Groceries");
        assert_eq!(note.content, "");
        assert_eq!(db.note(&note.id).unwrap(), note);
    }

    #[test]
    fn changes_only_the_chosen_note() {
        let mut db = Database::open_in_memory();
        let note = db.create_note("Groceries").unwrap();
        let other = db.create_note("Ideas").unwrap();

        db.set_title(&note.id, "Shopping").unwrap();
        db.set_content(&note.id, "Milk, 'eggs' and café 🥐").unwrap();

        let changed = db.note(&note.id).unwrap();
        assert_eq!(changed.title, "Shopping");
        assert_eq!(changed.content, "Milk, 'eggs' and café 🥐");
        assert_eq!(changed.created, note.created);
        assert_eq!(db.note(&other.id).unwrap(), other);
    }

    #[test]
    fn lists_recently_changed_notes_first() {
        fn titles(db: &Database) -> Vec<String> {
            db.list_notes().unwrap().into_iter().map(|n| n.title).collect()
        }

        let mut db = Database::open_in_memory();
        let old = db.create_note("Old").unwrap();
        db.create_note("New").unwrap();
        db.conn
            .execute("UPDATE notes SET updated = 1 WHERE id = ?1", [&old.id])
            .unwrap();

        assert_eq!(titles(&db), ["New", "Old"]);

        db.conn.execute("UPDATE notes SET updated = 2", []).unwrap();
        db.set_content(&old.id, "Edited").unwrap();
        assert_eq!(titles(&db), ["Old", "New"]);
    }

    #[test]
    fn missing_notes_are_errors() {
        let mut db = Database::open_in_memory();

        assert!(matches!(db.note("nope"), Err(Error::NoteNotFound(_))));
        assert!(matches!(db.set_title("nope", "x"), Err(Error::NoteNotFound(_))));
        assert!(matches!(db.set_content("nope", "x"), Err(Error::NoteNotFound(_))));
    }
}
