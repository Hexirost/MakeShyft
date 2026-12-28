use std::{
    path::Path,
    time::{Duration, Instant},
};

use rusqlite::{
    Connection, ErrorCode, OpenFlags,
    config::DbConfig,
    hooks::{AuthAction, AuthContext, Authorization},
    limits::Limit,
    params_from_iter,
    types::{Value, ValueRef},
};

use crate::{
    Database, Error, Result,
    db::set_up_tables,
    note_data::{SCHEMA, VERSION},
};

const TIME_LIMIT: Duration = Duration::from_secs(2);
const MAX_SQL: usize = 10_000;
const MAX_VALUE: i32 = 1_000_000;
const MAX_RESULT: usize = 10_000_000;
const MAX_PAGES: i32 = if cfg!(test) { 250 } else { 25_600 };

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source<'a> {
    Own,
    Notes,
    Other(&'a str),
}

#[derive(Debug, Clone, PartialEq)]
pub enum SqlValue {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SqlResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<SqlValue>>,
    pub changed: u64,
}

impl Database {
    pub fn run_sql(
        &self,
        id: &str,
        source: Source,
        sql: &str,
        values: &[SqlValue],
    ) -> Result<SqlResult> {
        self.check_note(id)?;
        if sql.len() > MAX_SQL {
            return Err(Error::Invalid("that SQL command is too long"));
        }
        let mut conn = match source {
            Source::Own => {
                let conn = self.open_note_data(id)?;
                conn.pragma_update(None, "max_page_count", MAX_PAGES)?;
                conn
            }
            Source::Notes => open_read_only(&self.folder.join("main.db"))?,
            Source::Other(other) => self.open_other(other)?,
        };
        restrict(&mut conn, source == Source::Own)?;
        execute(&conn, sql, values).map_err(explain)
    }

    fn open_other(&self, id: &str) -> Result<Connection> {
        if self.has_note_data(id)? {
            drop(self.open_note_data(id)?);
            return open_read_only(&self.note_data_path(id)?);
        }
        let mut conn = Connection::open_in_memory()?;
        set_up_tables(&mut conn, VERSION, SCHEMA)?;
        Ok(conn)
    }
}

fn open_read_only(path: &Path) -> Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    Ok(Connection::open_with_flags(path, flags)?)
}

fn restrict(conn: &mut Connection, can_write: bool) -> Result<()> {
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    conn.set_limit(Limit::SQLITE_LIMIT_LENGTH, MAX_VALUE)?;
    conn.set_limit(Limit::SQLITE_LIMIT_ATTACHED, 0)?;
    conn.set_limit(Limit::SQLITE_LIMIT_LIKE_PATTERN_LENGTH, 100)?;

    let started = Instant::now();
    conn.progress_handler(1000, Some(move || started.elapsed() > TIME_LIMIT))?;
    conn.authorizer(Some(move |context: AuthContext<'_>| {
        if is_allowed(context.action, can_write) {
            Authorization::Allow
        } else {
            Authorization::Deny
        }
    }))?;
    Ok(())
}

fn is_allowed(action: AuthAction<'_>, can_write: bool) -> bool {
    match action {
        AuthAction::Select | AuthAction::Recursive | AuthAction::Read { .. } => true,
        AuthAction::Function { function_name } => {
            !function_name.eq_ignore_ascii_case("load_extension")
        }
        AuthAction::Insert { table_name }
        | AuthAction::Delete { table_name }
        | AuthAction::Update { table_name, .. } => can_write && !table_name.starts_with("sqlite_"),
        _ => false,
    }
}

fn execute(conn: &Connection, sql: &str, values: &[SqlValue]) -> Result<SqlResult> {
    let mut statement = conn.prepare(sql)?;
    let columns: Vec<String> = statement
        .column_names()
        .into_iter()
        .map(String::from)
        .collect();
    let mut found = Vec::new();
    let mut size = 0;
    let mut rows = statement.query(params_from_iter(values.iter().map(to_sqlite)))?;
    while let Some(row) = rows.next()? {
        let mut cells = Vec::with_capacity(columns.len());
        for index in 0..columns.len() {
            let cell = from_sqlite(row.get_ref(index)?)?;
            size += 16;
            if let SqlValue::Text(text) = &cell {
                size += text.len();
            }
            cells.push(cell);
        }
        if size > MAX_RESULT {
            return Err(Error::Invalid("that asks for too much data at once"));
        }
        found.push(cells);
    }
    drop(rows);
    Ok(SqlResult { columns, rows: found, changed: conn.changes() })
}

fn to_sqlite(value: &SqlValue) -> Value {
    match value {
        SqlValue::Null => Value::Null,
        SqlValue::Integer(number) => Value::Integer(*number),
        SqlValue::Real(number) => Value::Real(*number),
        SqlValue::Text(text) => Value::Text(text.clone()),
    }
}

fn from_sqlite(value: ValueRef<'_>) -> Result<SqlValue> {
    match value {
        ValueRef::Null => Ok(SqlValue::Null),
        ValueRef::Integer(number) => Ok(SqlValue::Integer(number)),
        ValueRef::Real(number) => Ok(SqlValue::Real(number)),
        ValueRef::Text(text) => Ok(SqlValue::Text(String::from_utf8_lossy(text).into_owned())),
        ValueRef::Blob(_) => Err(Error::Invalid("mini apps can't use binary values")),
    }
}

fn explain(error: Error) -> Error {
    let code = match &error {
        Error::Database(inner) => inner.sqlite_error_code(),
        _ => None,
    };
    match code {
        Some(ErrorCode::AuthorizationForStatementDenied) => Error::NotAllowed,
        Some(ErrorCode::OperationInterrupted) => Error::TooSlow,
        Some(ErrorCode::DiskFull) => Error::Invalid("there's no space left to save this"),
        _ => error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COUNT: &str =
        "WITH RECURSIVE c (x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c)";

    fn text(value: &str) -> SqlValue {
        SqlValue::Text(value.into())
    }

    #[test]
    fn runs_sql_on_its_own_tables() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path()).unwrap();
        let note = db.create_note("A").unwrap();
        let run = |sql, values: &[SqlValue]| db.run_sql(&note.id, Source::Own, sql, values);

        let added = run(
            "INSERT INTO data VALUES (?1, ?2), ('b', '2')",
            &[text("a"), text("1")],
        )
        .unwrap();
        assert_eq!(added.changed, 2);

        let result = run("SELECT key, value FROM data ORDER BY key", &[]).unwrap();
        assert_eq!(result.columns, ["key", "value"]);
        assert_eq!(result.rows, [[text("a"), text("1")], [text("b"), text("2")]]);
        assert_eq!(db.value(&note.id, "a").unwrap().as_deref(), Some("1"));
    }

    #[test]
    fn other_notes_can_be_read_but_not_changed() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path()).unwrap();
        let app = db.create_note("App").unwrap();
        let other = db.create_note("Other").unwrap();
        db.set_value(&other.id, "x", "1").unwrap();
        let data = Source::Other(&other.id);
        let run = |source, sql| db.run_sql(&app.id, source, sql, &[]);

        let titles = run(Source::Notes, "SELECT title FROM notes ORDER BY title").unwrap();
        assert_eq!(titles.rows, [[text("App")], [text("Other")]]);
        let values = run(data, "SELECT value FROM data").unwrap();
        assert_eq!(values.rows, [[text("1")]]);

        for (source, sql) in [
            (Source::Notes, "UPDATE notes SET title = 'x'"),
            (Source::Notes, "UPDATE notes SET content = 'x'"),
            (Source::Notes, "DELETE FROM notes"),
            (Source::Notes, "INSERT INTO folders VALUES ('x')"),
            (data, "UPDATE data SET value = '2'"),
            (data, "DELETE FROM data"),
            (data, "INSERT INTO data VALUES ('y', '1')"),
        ] {
            assert!(matches!(run(source, sql), Err(Error::NotAllowed)), "{sql}");
        }
        assert_eq!(db.note(&other.id).unwrap(), other);
        assert_eq!(
            db.values(&other.id).unwrap(),
            [("x".to_owned(), "1".to_owned())]
        );
    }

    #[test]
    fn read_only_connections_refuse_writes_by_themselves() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path()).unwrap();
        let note = db.create_note("A").unwrap();
        db.set_value(&note.id, "x", "1").unwrap();

        let main = open_read_only(&folder.path().join("main.db")).unwrap();
        assert!(main.execute("DELETE FROM notes", []).is_err());
        let data = db.open_other(&note.id).unwrap();
        assert!(data.execute("DELETE FROM data", []).is_err());
    }

    #[test]
    fn dangerous_commands_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path()).unwrap();
        let app = db.create_note("App").unwrap();
        let other = db.create_note("Other").unwrap();
        db.set_value(&app.id, "x", "1").unwrap();
        db.set_value(&other.id, "x", "1").unwrap();
        let main = folder.path().join("main.db").display().to_string();
        let stolen = folder.path().join("stolen.db");

        let commands = [
            format!("ATTACH '{main}' AS other"),
            format!("VACUUM INTO '{}'", stolen.display()),
            "VACUUM".into(),
            "PRAGMA journal_mode = OFF".into(),
            "PRAGMA writable_schema = ON".into(),
            "PRAGMA max_page_count = 1000000".into(),
            "SELECT * FROM pragma_table_info('data')".into(),
            "CREATE TABLE extra (id TEXT)".into(),
            "CREATE TEMP TABLE extra (id TEXT)".into(),
            "CREATE VIEW extra AS SELECT 1".into(),
            "CREATE TRIGGER extra AFTER INSERT ON data BEGIN SELECT 1; END".into(),
            "CREATE VIRTUAL TABLE extra USING fts5 (x)".into(),
            "DROP TABLE data".into(),
            "ALTER TABLE data RENAME TO extra".into(),
            "DELETE FROM sqlite_master".into(),
            "BEGIN".into(),
            "SAVEPOINT x".into(),
            "REINDEX".into(),
            "ANALYZE".into(),
            "SELECT load_extension('x')".into(),
            "SELECT 1; DELETE FROM data".into(),
            "".into(),
        ];
        for source in [Source::Own, Source::Notes, Source::Other(&other.id)] {
            for sql in &commands {
                assert!(db.run_sql(&app.id, source, sql, &[]).is_err(), "{sql}");
            }
        }
        assert!(!stolen.exists());
        assert_eq!(db.values(&app.id).unwrap().len(), 1);
        assert_eq!(db.values(&other.id).unwrap().len(), 1);
        assert_eq!(db.list_notes().unwrap().len(), 2);
    }

    #[test]
    fn slow_commands_are_stopped() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path()).unwrap();
        let note = db.create_note("A").unwrap();

        let sql = format!("{COUNT} SELECT count(*) FROM c");
        assert!(matches!(
            db.run_sql(&note.id, Source::Own, &sql, &[]),
            Err(Error::TooSlow)
        ));
    }

    #[test]
    fn oversized_requests_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path()).unwrap();
        let note = db.create_note("A").unwrap();

        for sql in [
            format!("{COUNT} SELECT printf('%100000d', x) FROM c"),
            format!(
                "{COUNT} INSERT INTO data SELECT x, json_quote(printf('%900000d', x)) FROM c LIMIT 2"
            ),
            "SELECT 1;".repeat(2000),
        ] {
            assert!(matches!(
                db.run_sql(&note.id, Source::Own, &sql, &[]),
                Err(Error::Invalid(_))
            ));
        }
        assert!(db.values(&note.id).unwrap().is_empty());
    }
}
