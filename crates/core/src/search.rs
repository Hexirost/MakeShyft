use crate::{Database, NoteSummary, Result};

#[derive(Debug, Clone, PartialEq)]
pub struct SearchResult {
    pub note: NoteSummary,
    pub excerpt: String,
}

impl Database {
    pub fn search(&self, text: &str) -> Result<Vec<SearchResult>> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let query = words
            .iter()
            .filter(|word| word.chars().count() >= 3)
            .map(|word| format!("\"{}\"", word.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" ");

        if words.is_empty() {
            Ok(Vec::new())
        } else if query.is_empty() {
            self.search_titles(&words)
        } else {
            self.search_index(&query)
        }
    }

    fn search_titles(&self, words: &[&str]) -> Result<Vec<SearchResult>> {
        let results = self
            .list_notes()?
            .into_iter()
            .filter(|note| {
                let title = note.title.to_lowercase();
                words.iter().all(|word| title.contains(&word.to_lowercase()))
            })
            .take(50)
            .map(|note| SearchResult { note, excerpt: String::new() })
            .collect();
        Ok(results)
    }

    fn search_index(&self, query: &str) -> Result<Vec<SearchResult>> {
        let mut statement = self.conn.prepare(
            "SELECT notes.id, notes.title, notes.folder, notes.updated,
                    snippet(notes_search, 1, '', '', '…', 64)
             FROM notes_search
             JOIN notes ON notes.number = notes_search.rowid
             WHERE notes_search MATCH ?1 AND notes.trashed IS NULL
             ORDER BY bm25(notes_search, 10.0, 1.0), notes.updated DESC
             LIMIT 50",
        )?;
        let results = statement
            .query_map([query], |row| {
                Ok(SearchResult {
                    note: NoteSummary {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        folder: row.get(2)?,
                        updated: row.get(3)?,
                        trashed: None,
                    },
                    excerpt: row.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(db: &Database, text: &str) -> Vec<String> {
        db.search(text)
            .unwrap()
            .into_iter()
            .map(|result| result.note.title)
            .collect()
    }

    #[test]
    fn finds_words_in_titles_and_text() {
        let mut db = Database::open_in_memory();
        let trip = db.create_note("Trip").unwrap();
        let food = db.create_note("Shopping").unwrap();
        db.set_content(&trip.id, "Book a café in Montréal").unwrap();
        db.set_content(&food.id, "Milk and eggs").unwrap();

        assert_eq!(found(&db, "SHOP"), ["Shopping"]);
        assert_eq!(found(&db, "cafe"), ["Trip"]);
        assert_eq!(found(&db, "mont book"), ["Trip"]);
        assert!(found(&db, "cafe milk").is_empty());
        assert!(db.search("cafe").unwrap()[0].excerpt.contains("café"));
    }

    #[test]
    fn matches_inside_words_and_short_searches_check_titles() {
        let mut db = Database::open_in_memory();
        db.create_note("Notebook").unwrap();
        let other = db.create_note("Ideas").unwrap();
        db.set_content(&other.id, "no").unwrap();

        assert_eq!(found(&db, "book"), ["Notebook"]);
        assert_eq!(found(&db, "no"), ["Notebook"]);
    }

    #[test]
    fn title_matches_come_first() {
        let mut db = Database::open_in_memory();
        db.create_note("Budget").unwrap();
        let ideas = db.create_note("Ideas").unwrap();
        db.set_content(&ideas.id, "A budget for the budget").unwrap();

        assert_eq!(found(&db, "budget"), ["Budget", "Ideas"]);
    }

    #[test]
    fn follows_edits_and_deletions() {
        let mut db = Database::open_in_memory();
        let note = db.create_note("Fruit").unwrap();
        db.set_content(&note.id, "apple").unwrap();
        db.set_content(&note.id, "pear").unwrap();
        db.set_title(&note.id, "Snacks").unwrap();
        db.set_folder(&note.id, Some("Food")).unwrap();

        assert!(found(&db, "apple").is_empty());
        assert!(found(&db, "fruit").is_empty());
        assert_eq!(found(&db, "pear snacks"), ["Snacks"]);

        db.conn.execute("DELETE FROM notes", []).unwrap();
        assert!(found(&db, "pear").is_empty());
    }

    #[test]
    fn symbols_are_safe_to_type() {
        let db = Database::open_in_memory();
        db.create_note("C++ \"draft\"").unwrap();

        assert_eq!(found(&db, "c++"), ["C++ \"draft\""]);
        assert_eq!(found(&db, "\"draft\""), ["C++ \"draft\""]);
        for text in ["", "  ", "*", "-", "(", "AND OR NOT", "title:draft", "dra*"] {
            assert!(found(&db, text).is_empty());
        }
    }
}
