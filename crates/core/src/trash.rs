use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    Database, Error, NoteSummary, Result,
    folders::ensure_folder,
    notes::{must_exist, now},
};

const KEEP_FOR: i64 = 30 * 24 * 60 * 60 * 1000;

impl Database {
    pub fn trash_note(&self, id: &str) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE notes SET trashed = coalesce(trashed, ?2) WHERE id = ?1",
            params![id, now()],
        )?;
        must_exist(id, changed)
    }

    pub fn list_trash(&self) -> Result<Vec<NoteSummary>> {
        self.summaries("WHERE trashed IS NOT NULL", [])
    }

    pub fn restore_note(&mut self, id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        let folder: Option<String> = tx
            .query_row("SELECT folder FROM notes WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?
            .ok_or_else(|| Error::NoteNotFound(id.to_owned()))?;
        let folder = folder.map(|path| ensure_folder(&tx, &path)).transpose()?;
        tx.execute(
            "UPDATE notes SET trashed = NULL, folder = ?2 WHERE id = ?1",
            params![id, folder],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_note(&mut self, id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        let trashed: Option<i64> = tx
            .query_row("SELECT trashed FROM notes WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?
            .ok_or_else(|| Error::NoteNotFound(id.to_owned()))?;
        if trashed.is_none() {
            return Err(Error::Invalid(
                "only notes in the trash can be permanently deleted",
            ));
        }
        erase(&tx, id)?;
        tx.commit()?;
        self.remove_note_data(id);
        Ok(())
    }

    pub fn delete_old_trash(&mut self) -> Result<Vec<String>> {
        let tx = self.conn.transaction()?;
        let ids = old_trash(&tx, now() - KEEP_FOR)?;
        for id in &ids {
            erase(&tx, id)?;
        }
        tx.commit()?;
        ids.iter().for_each(|id| self.remove_note_data(id));
        Ok(ids)
    }
}

fn old_trash(conn: &Connection, before: i64) -> Result<Vec<String>> {
    let mut statement = conn.prepare("SELECT id FROM notes WHERE trashed <= ?1")?;
    let ids = statement
        .query_map([before], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

fn erase(conn: &Connection, id: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO deleted_notes (id, deleted) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
        params![id, now()],
    )?;
    conn.execute("DELETE FROM notes WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(notes: Vec<NoteSummary>) -> Vec<String> {
        notes.into_iter().map(|note| note.title).collect()
    }

    fn markers(db: &Database) -> i64 {
        db.conn
            .query_row("SELECT count(*) FROM deleted_notes", [], |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn trashed_notes_are_hidden_but_kept() {
        let mut db = Database::open_in_memory();
        let plan = db.create_note("Plan").unwrap();
        let budget = db.create_note("Budget").unwrap();
        let text = format!("costs [](note:{})", plan.id);
        db.set_content(&budget.id, &text).unwrap();
        db.set_content(&plan.id, &format!("[](note:{})", budget.id)).unwrap();
        db.set_folder(&budget.id, Some("Home")).unwrap();
        db.add_tag(&budget.id, "money").unwrap();

        db.trash_note(&budget.id).unwrap();

        assert_eq!(titles(db.list_notes().unwrap()), ["Plan"]);
        assert!(db.notes_in_folder(Some("Home")).unwrap().is_empty());
        assert!(db.notes_with_tag("money").unwrap().is_empty());
        assert!(db.list_tags().unwrap().is_empty());
        assert!(db.search("costs").unwrap().is_empty());
        assert!(db.search("bu").unwrap().is_empty());
        assert!(db.links_to(&plan.id).unwrap().is_empty());
        assert!(db.links_from(&plan.id).unwrap()[0].trashed.is_some());
        assert_eq!(titles(db.list_trash().unwrap()), ["Budget"]);

        db.restore_note(&budget.id).unwrap();

        let restored = db.note(&budget.id).unwrap();
        assert_eq!(restored.content, text);
        assert_eq!(restored.folder.as_deref(), Some("Home"));
        assert_eq!(restored.tags, ["money"]);
        assert_eq!(restored.trashed, None);
        assert_eq!(db.search("costs").unwrap().len(), 1);
    }

    #[test]
    fn deleting_a_folder_trashes_everything_inside() {
        let mut db = Database::open_in_memory();
        for (title, folder) in [
            ("A", "Work"),
            ("B", "Work/Projects"),
            ("C", "Workshop"),
        ] {
            let note = db.create_note(title).unwrap();
            db.set_folder(&note.id, Some(folder)).unwrap();
        }

        db.delete_folder("work").unwrap();

        assert_eq!(titles(db.list_notes().unwrap()), ["C"]);
        assert_eq!(db.list_trash().unwrap().len(), 2);
        assert_eq!(db.list_folders().unwrap(), ["Workshop"]);
        assert!(matches!(
            db.delete_folder("Work"),
            Err(Error::FolderNotFound(_))
        ));
    }

    #[test]
    fn restoring_brings_back_a_deleted_folder() {
        let mut db = Database::open_in_memory();
        let note = db.create_note("A").unwrap();
        db.set_folder(&note.id, Some("Work/Projects")).unwrap();
        db.delete_folder("Work").unwrap();

        db.restore_note(&note.id).unwrap();

        assert_eq!(db.list_folders().unwrap(), ["Work", "Work/Projects"]);
        assert_eq!(db.notes_in_folder(Some("Work/Projects")).unwrap().len(), 1);
    }

    #[test]
    fn only_trashed_notes_can_be_permanently_deleted() {
        let mut db = Database::open_in_memory();
        let note = db.create_note("A").unwrap();
        assert!(matches!(db.delete_note(&note.id), Err(Error::Invalid(_))));

        db.trash_note(&note.id).unwrap();
        db.delete_note(&note.id).unwrap();

        assert!(matches!(db.note(&note.id), Err(Error::NoteNotFound(_))));
        assert_eq!(markers(&db), 1);
    }

    #[test]
    fn trash_is_kept_for_30_days() {
        let mut db = Database::open_in_memory();
        let day = 24 * 60 * 60 * 1000;
        for (title, days) in [("Old", 31), ("Recent", 29)] {
            let note = db.create_note(title).unwrap();
            db.conn
                .execute(
                    "UPDATE notes SET trashed = ?2 WHERE id = ?1",
                    params![note.id, now() - days * day],
                )
                .unwrap();
        }
        db.create_note("Normal").unwrap();

        assert_eq!(db.delete_old_trash().unwrap().len(), 1);

        assert_eq!(titles(db.list_trash().unwrap()), ["Recent"]);
        assert_eq!(titles(db.list_notes().unwrap()), ["Normal"]);
        assert_eq!(markers(&db), 1);
    }
}
