use std::collections::BTreeSet;

use rusqlite::Connection;
use uuid::Uuid;

use crate::{Database, NoteSummary, Result};

impl Database {
    pub fn links_from(&self, id: &str) -> Result<Vec<NoteSummary>> {
        self.summaries(
            "WHERE id IN (SELECT to_note FROM links WHERE from_note = ?1)",
            [id],
        )
    }

    pub fn links_to(&self, id: &str) -> Result<Vec<NoteSummary>> {
        self.summaries(
            "WHERE trashed IS NULL AND id IN (SELECT from_note FROM links WHERE to_note = ?1)",
            [id],
        )
    }

    pub fn missing_links(&self, id: &str) -> Result<Vec<String>> {
        let mut statement = self.conn.prepare(
            "SELECT to_note FROM links
             WHERE from_note = ?1 AND to_note NOT IN (SELECT id FROM notes)
             ORDER BY to_note",
        )?;
        let missing = statement
            .query_map([id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(missing)
    }
}

pub(crate) fn save_links(conn: &Connection, id: &str, content: &str) -> Result<()> {
    conn.execute("DELETE FROM links WHERE from_note = ?1", [id])?;
    for target in linked_ids(content) {
        if target != id {
            conn.execute(
                "INSERT INTO links (from_note, to_note) VALUES (?1, ?2)",
                [id, &target],
            )?;
        }
    }
    Ok(())
}

fn linked_ids(content: &str) -> BTreeSet<String> {
    content
        .split("](note:")
        .skip(1)
        .filter_map(|rest| rest.split_once(')'))
        .filter_map(|(id, _)| Uuid::parse_str(id).ok())
        .map(|id| id.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(notes: Vec<NoteSummary>) -> Vec<String> {
        notes.into_iter().map(|note| note.id).collect()
    }

    #[test]
    fn links_can_be_followed_both_ways() {
        let mut db = Database::open_in_memory();
        let plan = db.create_note("Plan").unwrap();
        let budget = db.create_note("Budget").unwrap();
        let text = format!("See [a](note:{0}) and [b](note:{0}).", budget.id);
        db.set_content(&plan.id, &text).unwrap();

        assert_eq!(ids(db.links_from(&plan.id).unwrap()), [budget.id.clone()]);
        assert_eq!(ids(db.links_to(&budget.id).unwrap()), [plan.id.clone()]);
        assert!(db.links_from(&budget.id).unwrap().is_empty());

        db.set_content(&plan.id, &format!("[](note:{})", budget.id)).unwrap();
        db.set_title(&budget.id, "Spending").unwrap();
        assert_eq!(db.links_from(&plan.id).unwrap()[0].title, "Spending");
    }

    #[test]
    fn editing_the_text_updates_its_links() {
        let mut db = Database::open_in_memory();
        let plan = db.create_note("Plan").unwrap();
        let old = db.create_note("Old").unwrap();
        let new = db.create_note("New").unwrap();
        db.set_content(&plan.id, &format!("[x](note:{})", old.id)).unwrap();
        db.set_content(&plan.id, &format!("[x](note:{})", new.id)).unwrap();

        assert!(db.links_to(&old.id).unwrap().is_empty());
        assert_eq!(ids(db.links_to(&new.id).unwrap()), [plan.id]);
    }

    #[test]
    fn unusable_links_are_left_out() {
        let mut db = Database::open_in_memory();
        let note = db.create_note("A").unwrap();
        let text = format!(
            "[self](note:{}) [missing](note:{}) [bad](note:nope) [web](https://example.com) [cut](note:",
            note.id,
            Uuid::new_v4()
        );
        db.set_content(&note.id, &text).unwrap();

        assert!(db.links_from(&note.id).unwrap().is_empty());
        assert!(db.links_to(&note.id).unwrap().is_empty());
        assert_eq!(db.note(&note.id).unwrap().content, text);
    }

    #[test]
    fn deleting_a_note_leaves_links_to_it_as_missing() {
        let mut db = Database::open_in_memory();
        let plan = db.create_note("Plan").unwrap();
        let budget = db.create_note("Budget").unwrap();
        let receipts = db.create_note("Receipts").unwrap();
        let text = format!("[Budget](note:{})", budget.id);
        db.set_content(&plan.id, &text).unwrap();
        db.set_content(&budget.id, &format!("[x](note:{})", receipts.id)).unwrap();
        assert!(db.missing_links(&plan.id).unwrap().is_empty());

        db.conn.execute("DELETE FROM notes WHERE id = ?1", [&budget.id]).unwrap();

        assert_eq!(db.missing_links(&plan.id).unwrap(), [budget.id]);
        assert_eq!(db.note(&plan.id).unwrap().content, text);
        assert!(db.links_to(&receipts.id).unwrap().is_empty());
    }
}
