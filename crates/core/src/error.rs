#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("file error: {0}")]
    File(#[from] std::io::Error),

    #[error("note not found: {0}")]
    NoteNotFound(String),

    #[error("folder not found: {0}")]
    FolderNotFound(String),

    #[error("a folder named {0} already exists")]
    FolderExists(String),

    #[error("tag not found: {0}")]
    TagNotFound(String),

    #[error("mini apps aren't allowed to do that")]
    NotAllowed,

    #[error("that took too long, so it was stopped")]
    TooSlow,

    #[error("{0}")]
    Invalid(&'static str),

    #[error("this database is version {found}, but this MakeShyft only supports up to {supported}")]
    DatabaseTooNew { found: i32, supported: i32 },
}

pub type Result<T> = std::result::Result<T, Error>;
