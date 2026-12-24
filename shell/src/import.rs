//! Reading a database of the earlier app (`recurring_payments`). Not covered
//! by proofs. The file is opened read-only and never changed.
//!
//! The earlier app kept amounts as floating-point numbers without a
//! direction, and dates as text. Everything is converted to whole cents and
//! day numbers here; a row that cannot be converted exactly stops the import.

use crate::core::Date;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

pub struct OldContract {
    pub id: u64,
    pub description: String,
}

/// A due payment of the earlier app. Amounts are cents as stored there,
/// before a direction is given to them.
pub struct OldDue {
    pub id: u64,
    pub contract_id: u64,
    pub amount: i64,
    pub paid: i64,
    pub day: i64,
    pub description: String,
}

pub struct OldPayment {
    pub id: u64,
    pub contract_id: u64,
    pub amount: i64,
    pub day: i64,
    pub description: String,
}

pub struct OldData {
    pub contracts: Vec<OldContract>,
    pub dues: Vec<OldDue>,
    pub payments: Vec<OldPayment>,
    /// Tables of the earlier app that are not imported, with their row counts.
    pub ignored: Vec<(String, u64)>,
}

/// Whole cents for an amount stored as a floating-point number.
pub fn cents(x: f64) -> Option<i64> {
    let scaled = x * 100.0;
    let whole = scaled.round();
    if !x.is_finite() || whole.abs() > 9.0e15 || (scaled - whole).abs() > 1e-6 {
        return None;
    }
    Some(whole as i64)
}

fn day(s: &str) -> Option<i64> {
    Date::parse(s.trim()).and_then(Date::to_day)
}

fn has_column(conn: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt.query_map([], |r| r.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Reads everything that can be imported from the file at `path`.
pub fn read(path: &Path) -> Result<OldData, String> {
    let sql = |e: rusqlite::Error| format!("The file could not be read as a database of the earlier app: {e}");
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(sql)?;
    for table in ["contracts", "due_payments", "actual_payments"] {
        let found: i64 = conn
            .query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1", [table], |r| r.get(0))
            .map_err(sql)?;
        if found == 0 || has_column(&conn, "contracts", "description").map_err(sql)? == false {
            return Err(format!(
                "This is not a database of the earlier app: it has no usable table `{table}`."
            ));
        }
    }
    if has_column(&conn, "due_payments", "amount_cents").map_err(sql)? {
        return Err("This is a database of this program, not of the earlier app. Open it with --db instead.".into());
    }

    let mut contracts = vec![];
    {
        let mut stmt = conn.prepare("SELECT id, description FROM contracts ORDER BY id").map_err(sql)?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).map_err(sql)?;
        for row in rows {
            let (id, description) = row.map_err(sql)?;
            if id <= 0 {
                return Err(format!("Contract {id} has a number that cannot be used."));
            }
            contracts.push(OldContract { id: id as u64, description });
        }
    }
    let known = |what: &str, id: i64, contract: i64| -> Result<u64, String> {
        if id <= 0 {
            return Err(format!("{what} {id} has a number that cannot be used."));
        }
        if !contracts.iter().any(|c| c.id as i64 == contract) {
            return Err(format!("{what} {id} belongs to contract {contract}, which does not exist."));
        }
        Ok(contract as u64)
    };
    let amount = |what: &str, id: i64, x: f64| {
        cents(x).ok_or(format!("{what} {id} has the amount {x}, which is not a whole number of cents."))
    };
    let date = |what: &str, id: i64, s: &str| {
        day(s).ok_or(format!("{what} {id} has the date `{s}`, which is not a date that exists written as YYYY-MM-DD."))
    };

    let mut dues = vec![];
    {
        let note = if has_column(&conn, "due_payments", "description").map_err(sql)? { "description" } else { "NULL" };
        let mut stmt = conn
            .prepare(&format!(
                "SELECT id, contract_id, due_amount, paid_amount, due_date, {note} FROM due_payments ORDER BY id"
            ))
            .map_err(sql)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, f64>(2)?,
                    r.get::<_, f64>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, Option<String>>(5)?,
                ))
            })
            .map_err(sql)?;
        for row in rows {
            let (id, contract, due, paid, when, description) = row.map_err(sql)?;
            let what = "Due payment";
            dues.push(OldDue {
                id: id as u64,
                contract_id: known(what, id, contract)?,
                amount: amount(what, id, due)?,
                paid: amount(what, id, paid)?,
                day: date(what, id, &when)?,
                description: description.unwrap_or_default(),
            });
        }
    }

    let mut payments = vec![];
    {
        let note = if has_column(&conn, "actual_payments", "description").map_err(sql)? { "description" } else { "NULL" };
        let mut stmt = conn
            .prepare(&format!("SELECT id, contract_id, paid_amount, date, {note} FROM actual_payments ORDER BY id"))
            .map_err(sql)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, f64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            })
            .map_err(sql)?;
        for row in rows {
            let (id, contract, paid, when, description) = row.map_err(sql)?;
            let what = "Actual payment";
            payments.push(OldPayment {
                id: id as u64,
                contract_id: known(what, id, contract)?,
                amount: amount(what, id, paid)?,
                day: date(what, id, &when)?,
                description: description.unwrap_or_default(),
            });
        }
    }

    let mut ignored = vec![];
    {
        let mut stmt = conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
                 AND name NOT IN ('contracts', 'due_payments', 'actual_payments') ORDER BY name",
            )
            .map_err(sql)?;
        let names: Vec<String> =
            stmt.query_map([], |r| r.get(0)).map_err(sql)?.collect::<rusqlite::Result<_>>().map_err(sql)?;
        for name in names {
            let quoted = name.replace('"', "\"\"");
            let n: i64 = conn.query_row(&format!("SELECT count(*) FROM \"{quoted}\""), [], |r| r.get(0)).map_err(sql)?;
            if n > 0 {
                ignored.push((name, n as u64));
            }
        }
    }
    Ok(OldData { contracts, dues, payments, ignored })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A file laid out like a database of the earlier app.
    pub fn old_file(name: &str, extra: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("pp_import_{}_{name}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(&format!(
            "CREATE TABLE contracts (id INTEGER PRIMARY KEY, description TEXT NOT NULL);
             CREATE TABLE due_payments (id INTEGER PRIMARY KEY, contract_id INTEGER NOT NULL,
                 due_amount REAL NOT NULL, due_date TEXT NOT NULL, paid_amount REAL NOT NULL,
                 settled INTEGER NOT NULL, description TEXT);
             CREATE TABLE actual_payments (id INTEGER PRIMARY KEY, contract_id INTEGER NOT NULL,
                 paid_amount REAL NOT NULL, date TEXT NOT NULL, description TEXT);
             CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT);
             INSERT INTO items VALUES (1, 'old');
             INSERT INTO contracts VALUES (1, 'Tenant'), (2, 'Cleaner');
             INSERT INTO due_payments VALUES (1, 1, 500.0, '2026-05-01', 200.0, 0, NULL);
             INSERT INTO due_payments VALUES (2, 2, 80.1, '2026-05-03', 0.0, 0, 'May');
             INSERT INTO actual_payments VALUES (1, 1, 1700.0, '2024-04-17', 'April');
             INSERT INTO actual_payments VALUES (2, 2, 19.99, '2024-02-29', NULL);
             {extra}"
        ))
        .unwrap();
        path
    }

    #[test]
    fn amounts_become_whole_cents_or_are_refused() {
        assert_eq!(cents(1700.0), Some(170_000));
        assert_eq!(cents(19.99), Some(1_999));
        assert_eq!(cents(80.1), Some(8_010));
        assert_eq!(cents(0.07), Some(7));
        assert_eq!(cents(-0.29), Some(-29));
        assert_eq!(cents(1.005), None);
        assert_eq!(cents(1.0 / 3.0), None);
        assert_eq!(cents(f64::NAN), None);
        assert_eq!(cents(f64::INFINITY), None);
        assert_eq!(cents(1e300), None);
    }

    #[test]
    fn an_old_file_is_read_without_being_changed() {
        let path = old_file("read", "");
        let before = std::fs::read(&path).unwrap();
        let old = read(&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(old.contracts.len(), 2);
        assert_eq!((old.dues[0].amount, old.dues[0].paid, old.dues[0].description.as_str()), (50_000, 20_000, ""));
        assert_eq!((old.dues[1].amount, old.dues[1].description.as_str()), (8_010, "May"));
        assert_eq!(Date::from_day(old.payments[1].day).to_string(), "2024-02-29");
        assert_eq!(old.payments[1].amount, 1_999);
        assert_eq!(old.ignored, vec![("items".to_string(), 1)]);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn rows_that_cannot_be_converted_stop_the_import() {
        for (name, extra, expect) in [
            ("date", "INSERT INTO actual_payments VALUES (3, 1, 5.0, '2025-02-30', NULL);", "Actual payment 3 has the date"),
            ("cents", "INSERT INTO due_payments VALUES (3, 1, 5.555, '2025-02-03', 0, 0, NULL);", "Due payment 3 has the amount"),
            ("contract", "INSERT INTO due_payments VALUES (3, 7, 5.0, '2025-02-03', 0, 0, NULL);", "contract 7, which does not exist"),
        ] {
            let path = old_file(name, extra);
            let error = read(&path).err().unwrap();
            assert!(error.contains(expect), "{error}");
            std::fs::remove_file(path).unwrap();
        }
        let path = std::env::temp_dir().join(format!("pp_import_{}_text.db", std::process::id()));
        std::fs::write(&path, "not a database").unwrap();
        assert!(read(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
