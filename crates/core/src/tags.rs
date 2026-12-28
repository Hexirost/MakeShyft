use rusqlite::{Connection, OptionalExtension};

use crate::{Database, Error, Result, notes::clean_name};

impl Database {
    pub fn list_tags(&self) -> Result<Vec<String>> {
        let mut statement = self.conn.prepare(
            "SELECT DISTINCT tag FROM tags
             WHERE note_id IN (SELECT id FROM notes WHERE trashed IS NULL)
             ORDER BY tag",
        )?;
        let tags = statement
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(tags)
    }

    pub fn add_tag(&self, id: &str, tag: &str) -> Result<()> {
        let tag = clean_name(tag)?;
        self.note(id)?;
        let tag = find_tag(&self.conn, tag)?.unwrap_or_else(|| tag.to_owned());
        self.conn.execute(
            "INSERT INTO tags (note_id, tag) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
            [id, &tag],
        )?;
        Ok(())
    }

    pub fn remove_tag(&self, id: &str, tag: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM tags WHERE note_id = ?1 AND tag = ?2", [id, tag])?;
        Ok(())
    }

    pub fn rename_tag(&mut self, from: &str, to: &str) -> Result<()> {
        let to = clean_name(to)?;
        let tx = self.conn.transaction()?;
        if find_tag(&tx, from)?.is_none() {
            return Err(Error::TagNotFound(from.to_owned()));
        }
        if from.eq_ignore_ascii_case(to) {
            tx.execute("UPDATE tags SET tag = ?2 WHERE tag = ?1", [from, to])?;
        } else {
            let to = find_tag(&tx, to)?.unwrap_or_else(|| to.to_owned());
            tx.execute(
                "UPDATE OR IGNORE tags SET tag = ?2 WHERE tag = ?1",
                [from, &to],
            )?;
            tx.execute("DELETE FROM tags WHERE tag = ?1", [from])?;
        }
        tx.commit()?;
        Ok(())
    }
}

pub(crate) fn tags_of(conn: &Connection, id: &str) -> Result<Vec<String>> {
    let mut statement = conn.prepare("SELECT tag FROM tags WHERE note_id = ?1 ORDER BY tag")?;
    let tags = statement
        .query_map([id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(tags)
}

fn find_tag(conn: &Connection, tag: &str) -> Result<Option<String>> {
    let found = conn
        .query_row("SELECT tag FROM tags WHERE tag = ?1 LIMIT 1", [tag], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capitals_do_not_make_a_new_tag() {
        let db = Database::open_in_memory();
        let a = db.create_note("A").unwrap();
        let b = db.create_note("B").unwrap();
        db.add_tag(&a.id, "Work").unwrap();
        db.add_tag(&a.id, "work").unwrap();
        db.add_tag(&b.id, " WORK ").unwrap();

        assert_eq!(db.note(&a.id).unwrap().tags, ["Work"]);
        assert_eq!(db.note(&b.id).unwrap().tags, ["Work"]);
        assert_eq!(db.notes_with_tag("work").unwrap().len(), 2);

        db.remove_tag(&a.id, "WORK").unwrap();
        assert_eq!(db.notes_with_tag("work").unwrap().len(), 1);
        assert!(matches!(db.add_tag(&a.id, " "), Err(Error::Invalid(_))));
        assert!(matches!(
            db.add_tag("nope", "Work"),
            Err(Error::NoteNotFound(_))
        ));
    }

    #[test]
    fn renaming_to_an_existing_tag_merges_them() {
        let mut db = Database::open_in_memory();
        let one = db.create_note("One").unwrap();
        let both = db.create_note("Both").unwrap();
        db.add_tag(&both.id, "Task").unwrap();
        db.add_tag(&both.id, "todo").unwrap();
        db.add_tag(&one.id, "todo").unwrap();

        db.rename_tag("todo", "task").unwrap();

        assert_eq!(db.note(&one.id).unwrap().tags, ["Task"]);
        assert_eq!(db.note(&both.id).unwrap().tags, ["Task"]);
        assert_eq!(db.list_tags().unwrap(), ["Task"]);
        assert!(matches!(
            db.rename_tag("todo", "x"),
            Err(Error::TagNotFound(_))
        ));
    }

    #[test]
    fn can_change_only_the_capitals_of_a_tag() {
        let mut db = Database::open_in_memory();
        let note = db.create_note("A").unwrap();
        db.add_tag(&note.id, "work").unwrap();

        db.rename_tag("work", "Work").unwrap();

        assert_eq!(db.note(&note.id).unwrap().tags, ["Work"]);
    }
}
