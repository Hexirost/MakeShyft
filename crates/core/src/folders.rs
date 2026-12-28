use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    Database, Error, Result,
    notes::{clean_name, must_exist, now},
};

impl Database {
    pub fn list_folders(&self) -> Result<Vec<String>> {
        let mut statement = self.conn.prepare("SELECT path FROM folders ORDER BY path")?;
        let folders = statement
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(folders)
    }

    pub fn create_folder(&mut self, path: &str) -> Result<String> {
        let tx = self.conn.transaction()?;
        let path = ensure_folder(&tx, path)?;
        tx.commit()?;
        Ok(path)
    }

    pub fn set_folder(&mut self, id: &str, folder: Option<&str>) -> Result<()> {
        let tx = self.conn.transaction()?;
        let folder = folder.map(|path| ensure_folder(&tx, path)).transpose()?;
        let changed = tx.execute(
            "UPDATE notes SET folder = ?2 WHERE id = ?1",
            params![id, folder],
        )?;
        must_exist(id, changed)?;
        tx.commit()?;
        Ok(())
    }

    pub fn rename_folder(&mut self, from: &str, to: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        let from = find_folder(&tx, from)?
            .ok_or_else(|| Error::FolderNotFound(from.to_owned()))?;
        let to = clean_path(to)?;

        if !from.eq_ignore_ascii_case(&to) && find_folder(&tx, &to)?.is_some() {
            return Err(Error::FolderExists(to));
        }
        let prefix = format!("{}/", from.to_ascii_lowercase());
        if to.to_ascii_lowercase().starts_with(&prefix) {
            return Err(Error::Invalid("a folder can't be moved inside itself"));
        }

        let to = match to.rsplit_once('/') {
            Some((parent, name)) => format!("{}/{name}", ensure_folder(&tx, parent)?),
            None => to,
        };
        for (table, column) in [("folders", "path"), ("notes", "folder")] {
            tx.execute(
                &format!(
                    "UPDATE {table}
                     SET {column} = ?2 || substr({column}, length(?1) + 1)
                     WHERE {}",
                    inside(column)
                ),
                [&from, &to],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_folder(&mut self, path: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        let path = find_folder(&tx, path)?
            .ok_or_else(|| Error::FolderNotFound(path.to_owned()))?;
        tx.execute(
            &format!(
                "UPDATE notes SET trashed = coalesce(trashed, ?2) WHERE {}",
                inside("folder")
            ),
            params![path, now()],
        )?;
        tx.execute(
            &format!("DELETE FROM folders WHERE {}", inside("path")),
            [&path],
        )?;
        tx.commit()?;
        Ok(())
    }
}

fn inside(column: &str) -> String {
    format!(
        "({column} = ?1
          OR substr({column}, 1, length(?1) + 1) COLLATE NOCASE = ?1 || '/')"
    )
}

fn clean_path(path: &str) -> Result<String> {
    let names = path
        .split('/')
        .map(clean_name)
        .collect::<Result<Vec<_>>>()?;
    Ok(names.join("/"))
}

fn find_folder(conn: &Connection, path: &str) -> Result<Option<String>> {
    let found = conn
        .query_row("SELECT path FROM folders WHERE path = ?1", [path], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(found)
}

pub(crate) fn ensure_folder(conn: &Connection, path: &str) -> Result<String> {
    let mut full = String::new();
    for name in path.split('/') {
        let name = clean_name(name)?;
        if !full.is_empty() {
            full.push('/');
        }
        full.push_str(name);
        conn.execute(
            "INSERT INTO folders (path) VALUES (?1) ON CONFLICT DO NOTHING",
            [&full],
        )?;
        full = conn.query_row("SELECT path FROM folders WHERE path = ?1", [&full], |row| {
            row.get(0)
        })?;
    }
    Ok(full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_parents_and_keeps_the_first_spelling() {
        let mut db = Database::open_in_memory();

        assert_eq!(db.create_folder("Work/Projects").unwrap(), "Work/Projects");
        assert_eq!(db.create_folder("work / PROJECTS").unwrap(), "Work/Projects");
        assert_eq!(db.create_folder("work/Ideas").unwrap(), "Work/Ideas");
        assert_eq!(
            db.list_folders().unwrap(),
            ["Work", "Work/Ideas", "Work/Projects"]
        );
        assert!(matches!(db.create_folder("Work//x"), Err(Error::Invalid(_))));
    }

    #[test]
    fn moves_notes_between_folders_and_the_inbox() {
        let mut db = Database::open_in_memory();
        let note = db.create_note("Plan").unwrap();
        assert_eq!(db.notes_in_folder(None).unwrap().len(), 1);

        db.set_folder(&note.id, Some("Work")).unwrap();
        assert_eq!(db.notes_in_folder(Some("work")).unwrap().len(), 1);
        assert_eq!(db.notes_in_folder(None).unwrap().len(), 0);

        db.set_folder(&note.id, None).unwrap();
        assert_eq!(db.note(&note.id).unwrap().folder, None);

        assert!(matches!(
            db.set_folder("nope", Some("New")),
            Err(Error::NoteNotFound(_))
        ));
        assert_eq!(db.list_folders().unwrap(), ["Work"]);
    }

    #[test]
    fn renames_everything_inside_a_folder() {
        let mut db = Database::open_in_memory();
        let inside = db.create_note("Inside").unwrap();
        let similar = db.create_note("Similar").unwrap();
        db.set_folder(&inside.id, Some("Work/Projects")).unwrap();
        db.set_folder(&similar.id, Some("Workshop")).unwrap();

        db.rename_folder("work", "Jobs").unwrap();
        assert_eq!(
            db.note(&inside.id).unwrap().folder.as_deref(),
            Some("Jobs/Projects")
        );
        assert_eq!(
            db.list_folders().unwrap(),
            ["Jobs", "Jobs/Projects", "Workshop"]
        );

        db.rename_folder("Jobs", "JOBS").unwrap();
        assert_eq!(
            db.note(&inside.id).unwrap().folder.as_deref(),
            Some("JOBS/Projects")
        );
    }

    #[test]
    fn refuses_unsafe_folder_renames() {
        let mut db = Database::open_in_memory();
        db.create_folder("Work").unwrap();
        db.create_folder("Home").unwrap();

        assert!(matches!(
            db.rename_folder("Work", "home"),
            Err(Error::FolderExists(_))
        ));
        assert!(matches!(
            db.rename_folder("Work", "work/Old"),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            db.rename_folder("Nope", "New"),
            Err(Error::FolderNotFound(_))
        ));
        assert_eq!(db.list_folders().unwrap(), ["Home", "Work"]);
    }
}
