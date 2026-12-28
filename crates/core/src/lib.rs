mod db;
mod error;
mod fields;
mod folders;
mod links;
mod note_data;
mod note_sql;
mod notes;
mod search;
mod tags;
mod trash;

pub use db::Database;
pub use error::{Error, Result};
pub use note_sql::{Source, SqlResult, SqlValue};
pub use fields::{Field, FieldValue};
pub use notes::{Note, NoteSummary};
pub use search::SearchResult;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_set() {
        assert!(!version().is_empty());
    }
}
