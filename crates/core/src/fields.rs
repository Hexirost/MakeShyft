use rusqlite::{Connection, params, types::Value};

use crate::{
    Database, Error, Result,
    notes::{clean_name, touch},
};

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: String,
    pub value: FieldValue,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    Text(String),
    Number(f64),
    Date(String),
    YesNo(bool),
}

impl Database {
    pub fn set_field(&mut self, id: &str, name: &str, value: &FieldValue) -> Result<()> {
        let name = clean_name(name)?;
        let tx = self.conn.transaction()?;
        check_value(&tx, value)?;
        let (kind, value) = match value {
            FieldValue::Text(text) => ("text", Value::Text(text.clone())),
            FieldValue::Number(number) => ("number", Value::Real(*number)),
            FieldValue::Date(date) => ("date", Value::Text(date.clone())),
            FieldValue::YesNo(yes) => ("yes_no", Value::Integer(i64::from(*yes))),
        };
        touch(&tx, id)?;
        tx.execute(
            "INSERT INTO fields (note_id, name, type, value) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (note_id, name)
             DO UPDATE SET type = excluded.type, value = excluded.value",
            params![id, name, kind, value],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn remove_field(&mut self, id: &str, name: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        touch(&tx, id)?;
        tx.execute(
            "DELETE FROM fields WHERE note_id = ?1 AND name = ?2",
            [id, name],
        )?;
        tx.commit()?;
        Ok(())
    }
}

pub(crate) fn fields_of(conn: &Connection, id: &str) -> Result<Vec<Field>> {
    let mut statement =
        conn.prepare("SELECT name, type, value FROM fields WHERE note_id = ?1 ORDER BY name")?;
    let fields = statement
        .query_map([id], |row| {
            let kind: String = row.get(1)?;
            let value = match kind.as_str() {
                "text" => FieldValue::Text(row.get(2)?),
                "number" => FieldValue::Number(row.get(2)?),
                "date" => FieldValue::Date(row.get(2)?),
                "yes_no" => FieldValue::YesNo(row.get(2)?),
                _ => unreachable!("the table only allows these types"),
            };
            Ok(Field { name: row.get(0)?, value })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(fields)
}

fn check_value(conn: &Connection, value: &FieldValue) -> Result<()> {
    match value {
        FieldValue::Number(number) if !number.is_finite() => {
            Err(Error::Invalid("that isn't a usable number"))
        }
        FieldValue::Date(date) => {
            let valid: bool = conn.query_row("SELECT date(?1) IS ?1", [date], |row| row.get(0))?;
            if valid {
                Ok(())
            } else {
                Err(Error::Invalid("dates must be real and look like 2027-01-05"))
            }
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_every_type_of_field() {
        let mut db = Database::open_in_memory();
        let note = db.create_note("Kitchen").unwrap();
        let fields = [
            ("budget", FieldValue::Number(5000.0)),
            ("done", FieldValue::YesNo(false)),
            ("due", FieldValue::Date("2027-01-05".into())),
            ("status", FieldValue::Text("active".into())),
        ];
        for (name, value) in &fields {
            db.set_field(&note.id, name, value).unwrap();
        }

        let saved = db.note(&note.id).unwrap().fields;
        let expected: Vec<_> = fields
            .map(|(name, value)| Field { name: name.into(), value })
            .into();
        assert_eq!(saved, expected);
    }

    #[test]
    fn a_name_is_used_once_per_note() {
        let mut db = Database::open_in_memory();
        let a = db.create_note("A").unwrap();
        let b = db.create_note("B").unwrap();
        let active = FieldValue::Text("active".into());
        db.set_field(&a.id, "Status", &active).unwrap();
        db.set_field(&b.id, "Status", &active).unwrap();
        db.set_field(&a.id, "status", &FieldValue::YesNo(true)).unwrap();

        let field = |value| Field { name: "Status".into(), value };
        assert_eq!(
            db.note(&a.id).unwrap().fields,
            [field(FieldValue::YesNo(true))]
        );
        assert_eq!(db.note(&b.id).unwrap().fields, [field(active)]);

        db.remove_field(&a.id, "STATUS").unwrap();
        assert!(db.note(&a.id).unwrap().fields.is_empty());
    }

    #[test]
    fn refuses_bad_values() {
        let mut db = Database::open_in_memory();
        let note = db.create_note("A").unwrap();

        for bad in ["2027-02-30", "2027-1-5", "tomorrow", "now", ""] {
            let value = FieldValue::Date(bad.into());
            assert!(matches!(
                db.set_field(&note.id, "due", &value),
                Err(Error::Invalid(_))
            ));
        }
        assert!(matches!(
            db.set_field(&note.id, "budget", &FieldValue::Number(f64::NAN)),
            Err(Error::Invalid(_))
        ));
        assert!(db.note(&note.id).unwrap().fields.is_empty());
    }
}
