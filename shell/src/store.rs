//! The database: one SQLite file.
//!
//! Amounts are stored as whole cents and dates as day numbers, exactly as the
//! proved core uses them. Every read of the due payments goes through the
//! core's consistency check, and every change is computed by the core and
//! written in a single transaction.
//!
//! This file is not covered by proofs.

use crate::core::{self, Date, DuePayment, Every};
use crate::import::OldData;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use std::fmt;
use std::path::Path;

const SCHEMA_VERSION: i64 = 2;

/// The most due payments one recurring entry may add.
pub const MAX_RECURRING: u64 = 600;

const SCHEMA: &str = "
CREATE TABLE account (
    id            INTEGER PRIMARY KEY CHECK (id = 1),
    balance_cents INTEGER NOT NULL
);
INSERT INTO account (id, balance_cents) VALUES (1, 0);

CREATE TABLE contracts (
    id          INTEGER PRIMARY KEY CHECK (id > 0),
    description TEXT NOT NULL
);

CREATE TABLE due_payments (
    id           INTEGER PRIMARY KEY CHECK (id > 0),
    contract_id  INTEGER NOT NULL REFERENCES contracts(id),
    amount_cents INTEGER NOT NULL,
    due_day      INTEGER NOT NULL,
    paid_cents   INTEGER NOT NULL,
    description  TEXT NOT NULL DEFAULT ''
);

CREATE TABLE actual_payments (
    id           INTEGER PRIMARY KEY CHECK (id > 0),
    contract_id  INTEGER NOT NULL REFERENCES contracts(id),
    amount_cents INTEGER NOT NULL,
    day          INTEGER NOT NULL,
    credit_cents INTEGER NOT NULL,
    description  TEXT NOT NULL DEFAULT '',
    parts_known  INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE payment_parts (
    payment_id INTEGER NOT NULL REFERENCES actual_payments(id),
    due_id     INTEGER NOT NULL REFERENCES due_payments(id),
    cents      INTEGER NOT NULL
);
";

/// Brings a database of format 1 to format 2. Payments recorded before did
/// not store their parts, so they are marked and cannot be undone.
const UPGRADE_1_TO_2: &str = "
ALTER TABLE actual_payments ADD COLUMN parts_known INTEGER NOT NULL DEFAULT 1;
UPDATE actual_payments SET parts_known = 0;
CREATE TABLE payment_parts (
    payment_id INTEGER NOT NULL REFERENCES actual_payments(id),
    due_id     INTEGER NOT NULL REFERENCES due_payments(id),
    cents      INTEGER NOT NULL
);
";

#[derive(Debug)]
pub enum Error {
    Sql(rusqlite::Error),
    /// The file is a database of another program or another version.
    NotOurs(String),
    /// The stored due payments fail the core's consistency check.
    Inconsistent,
    UnknownContract(u64),
    /// The balance would not fit in the stored number.
    TooLarge,
    File(String),
    /// The change is not allowed; the text says why.
    Refused(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Sql(e) => write!(f, "database error: {e}"),
            Error::NotOurs(why) => write!(f, "not a database of this program: {why}"),
            Error::Inconsistent => write!(
                f,
                "the stored due payments are inconsistent (an id is used twice, or a \
                 due payment is overpaid or paid in the wrong direction); nothing was changed"
            ),
            Error::UnknownContract(c) => write!(f, "there is no contract {c}"),
            Error::Refused(why) => write!(f, "{why}"),
            Error::File(why) => write!(f, "file error: {why}"),
            Error::TooLarge => write!(f, "the balance would be too large to store"),
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Sql(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Contract {
    pub id: u64,
    pub description: String,
}

/// A due payment together with its free-text description.
pub struct StoredDue {
    pub due: DuePayment,
    pub description: String,
}

pub struct ActualPayment {
    pub id: u64,
    pub contract_id: u64,
    pub amount: i64,
    pub day: i64,
    /// The part that could not be applied to any due payment.
    pub credit: i64,
    pub description: String,
    /// False for payments recorded before parts were stored.
    pub can_undo: bool,
}

pub struct Store {
    conn: Connection,
}

impl Store {
    /// Opens the database at `path`, creating it if the file does not exist.
    pub fn open(path: &Path) -> Result<Store> {
        Store::prepare(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> Store {
        Store::prepare(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn prepare(mut conn: Connection) -> Result<Store> {
        conn.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let tables: i64 =
            conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))?;
        if version == 0 && tables == 0 {
            let tx = conn.transaction()?;
            tx.execute_batch(SCHEMA)?;
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            tx.commit()?;
        } else if version == 1 {
            let tx = conn.transaction()?;
            tx.execute_batch(UPGRADE_1_TO_2)?;
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            tx.commit()?;
        } else if version != SCHEMA_VERSION {
            return Err(Error::NotOurs(format!(
                "expected format {SCHEMA_VERSION}, found {version}"
            )));
        }
        let store = Store { conn };
        store.dues()?; // refuse inconsistent data up front
        Ok(store)
    }

    pub fn balance(&self) -> Result<i64> {
        Ok(self.conn.query_row("SELECT balance_cents FROM account", [], |r| r.get(0))?)
    }

    /// Sets today's real balance.
    pub fn set_balance(&self, cents: i64) -> Result<()> {
        self.conn.execute("UPDATE account SET balance_cents = ?1", [cents])?;
        Ok(())
    }

    pub fn add_contract(&self, description: &str) -> Result<u64> {
        self.conn.execute("INSERT INTO contracts (description) VALUES (?1)", [description])?;
        Ok(self.conn.last_insert_rowid() as u64)
    }

    pub fn rename_contract(&self, id: u64, description: &str) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE contracts SET description = ?1 WHERE id = ?2",
            params![description, id as i64],
        )?;
        if n == 1 { Ok(()) } else { Err(Error::UnknownContract(id)) }
    }

    /// Deletes a contract that has no due payments and no recorded payments.
    pub fn delete_contract(&mut self, id: u64) -> Result<()> {
        let tx = self.conn.transaction()?;
        require_contract(&tx, id)?;
        let used: i64 = tx.query_row(
            "SELECT (SELECT count(*) FROM due_payments WHERE contract_id = ?1)
                  + (SELECT count(*) FROM actual_payments WHERE contract_id = ?1)",
            [id as i64],
            |r| r.get(0),
        )?;
        if used != 0 {
            return Err(Error::Refused(format!(
                "Contract {id} still has due payments or recorded payments, so it cannot be deleted."
            )));
        }
        tx.execute("DELETE FROM contracts WHERE id = ?1", [id as i64])?;
        tx.commit()?;
        Ok(())
    }

    pub fn contracts(&self) -> Result<Vec<Contract>> {
        let mut stmt = self.conn.prepare("SELECT id, description FROM contracts ORDER BY id")?;
        let rows = stmt.query_map([], |r| {
            Ok(Contract { id: r.get::<_, i64>(0)? as u64, description: r.get(1)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The stored due payments, ordered by due day. Fails if they are inconsistent.
    pub fn stored_dues(&self) -> Result<Vec<StoredDue>> {
        load_dues(&self.conn)
    }

    pub fn dues(&self) -> Result<Vec<DuePayment>> {
        Ok(self.stored_dues()?.into_iter().map(|s| s.due).collect())
    }

    /// Expected balance at the end of `day`.
    pub fn forecast(&self, day: i64) -> Result<i64> {
        Ok(core::forecast(self.balance()?, &self.dues()?, day))
    }

    /// Adds an unpaid due payment and returns it.
    pub fn add_due(
        &mut self,
        contract_id: u64,
        amount: i64,
        due_day: i64,
        description: &str,
    ) -> Result<DuePayment> {
        let tx = self.conn.transaction()?;
        require_contract(&tx, contract_id)?;
        let dues: Vec<DuePayment> = load_dues(&tx)?.into_iter().map(|s| s.due).collect();
        let new = core::add_due(&dues, contract_id, amount, due_day);
        tx.execute(
            "INSERT INTO due_payments (id, contract_id, amount_cents, due_day, paid_cents, description)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![new.id as i64, new.contract_id as i64, new.amount, new.due_day, new.paid, description],
        )?;
        tx.commit()?;
        Ok(new)
    }

    /// Adds `count` unpaid due payments, the first on `start` and the rest at
    /// the given interval, all with the same note. All are stored or none.
    pub fn add_recurring(
        &mut self,
        contract_id: u64,
        amount: i64,
        start: Date,
        every: Every,
        count: u64,
        description: &str,
    ) -> Result<Vec<DuePayment>> {
        if count > MAX_RECURRING {
            return Err(Error::Refused(format!(
                "At most {MAX_RECURRING} due payments can be added at once."
            )));
        }
        let tx = self.conn.transaction()?;
        require_contract(&tx, contract_id)?;
        let dues: Vec<DuePayment> = load_dues(&tx)?.into_iter().map(|s| s.due).collect();
        let Some(new) = core::add_recurring(&dues, contract_id, amount, start, every, count) else {
            return Err(Error::Refused(
                "A repeated due payment needs a first date that exists, at least one payment, \
                 and an interval of at least one."
                    .into(),
            ));
        };
        assert_eq!(new.len() as u64, count);
        for p in &new {
            tx.execute(
                "INSERT INTO due_payments (id, contract_id, amount_cents, due_day, paid_cents, description)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![p.id as i64, p.contract_id as i64, p.amount, p.due_day, p.paid, description],
            )?;
        }
        tx.commit()?;
        Ok(new)
    }

    /// Whether nothing has been entered yet: no contract, due payment or
    /// actual payment.
    pub fn is_empty(&self) -> Result<bool> {
        let n: i64 = self.conn.query_row(
            "SELECT (SELECT count(*) FROM contracts) + (SELECT count(*) FROM due_payments)
                  + (SELECT count(*) FROM actual_payments)",
            [],
            |r| r.get(0),
        )?;
        Ok(n == 0)
    }

    /// Takes over the contracts, due payments and actual payments of the
    /// earlier app, keeping their numbers. Amounts of the contracts listed
    /// in `money_out` become negative. Only into an empty database, and all
    /// or nothing.
    ///
    /// The balance is not touched. Imported actual payments are history:
    /// they are not applied to due payments (the due payments bring their
    /// own paid amounts) and cannot be undone.
    pub fn import(&mut self, old: &OldData, money_out: &[u64]) -> Result<()> {
        if !self.is_empty()? {
            return Err(Error::Refused(
                "Data can only be imported into an empty database: one with no contracts, \
                 due payments or actual payments yet."
                    .into(),
            ));
        }
        let signed = |contract: u64, cents: i64| if money_out.contains(&contract) { -cents } else { cents };
        let tx = self.conn.transaction()?;
        for c in &old.contracts {
            tx.execute(
                "INSERT INTO contracts (id, description) VALUES (?1, ?2)",
                params![c.id as i64, c.description],
            )?;
        }
        for d in &old.dues {
            tx.execute(
                "INSERT INTO due_payments (id, contract_id, amount_cents, due_day, paid_cents, description)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    d.id as i64,
                    d.contract_id as i64,
                    signed(d.contract_id, d.amount),
                    d.day,
                    signed(d.contract_id, d.paid),
                    d.description
                ],
            )?;
        }
        for p in &old.payments {
            tx.execute(
                "INSERT INTO actual_payments (id, contract_id, amount_cents, day, credit_cents, description, parts_known)
                 VALUES (?1, ?2, ?3, ?4, 0, ?5, 0)",
                params![p.id as i64, p.contract_id as i64, signed(p.contract_id, p.amount), p.day, p.description],
            )?;
        }
        // The core decides whether the imported due payments are usable
        // (R18): reading them back runs its check.
        match load_dues(&tx) {
            Ok(_) => {}
            Err(Error::Inconsistent) => {
                return Err(Error::Refused(
                    "The due payments in the file are not consistent: one of them has more paid \
                     than is due, or a negative amount paid. Nothing was imported."
                        .into(),
                ))
            }
            Err(other) => return Err(other),
        }
        tx.commit()?;
        Ok(())
    }

    /// Deletes a due payment on which nothing has been paid.
    pub fn delete_due(&mut self, id: u64) -> Result<()> {
        let tx = self.conn.transaction()?;
        let dues: Vec<DuePayment> = load_dues(&tx)?.into_iter().map(|s| s.due).collect();
        let Some(after) = core::remove_due(&dues, id) else {
            return Err(Error::Refused(if dues.iter().any(|p| p.id == id) {
                format!("Something has already been paid on due payment {id}, so it cannot be deleted.")
            } else {
                format!("There is no due payment {id}.")
            }));
        };
        // The core removes that one due payment and changes no other (R24).
        assert_eq!(after.len() + 1, dues.len());
        assert!(after.iter().all(|p| p.id != id));
        let n = tx.execute("DELETE FROM due_payments WHERE id = ?1", [id as i64])?;
        assert_eq!(n, 1);
        tx.commit()?;
        Ok(())
    }

    /// Changes the amount and due day of a due payment, and its description
    /// if one is given. Returns the due payment as stored afterwards.
    pub fn edit_due(
        &mut self,
        id: u64,
        amount: i64,
        due_day: i64,
        description: Option<&str>,
    ) -> Result<DuePayment> {
        let tx = self.conn.transaction()?;
        let dues: Vec<DuePayment> = load_dues(&tx)?.into_iter().map(|s| s.due).collect();
        let Some(after) = core::edit_due(&dues, id, amount, due_day) else {
            return Err(Error::Refused(if dues.iter().any(|p| p.id == id) {
                format!(
                    "What has already been paid on due payment {id} does not fit within the new amount."
                )
            } else {
                format!("There is no due payment {id}.")
            }));
        };
        // The core changes only the terms of that one due payment (R26).
        let new = after.iter().find(|p| p.id == id).expect("edited due payment").clone();
        let n = tx.execute(
            "UPDATE due_payments SET amount_cents = ?1, due_day = ?2 WHERE id = ?3",
            params![new.amount, new.due_day, id as i64],
        )?;
        assert_eq!(n, 1);
        if let Some(text) = description {
            tx.execute("UPDATE due_payments SET description = ?1 WHERE id = ?2", params![text, id as i64])?;
        }
        tx.commit()?;
        Ok(new)
    }

    /// Records an actual payment: applies it to the contract's due payments,
    /// moves the balance by the same amount and keeps a record of it. Returns
    /// the unallocated credit. Either all of this is stored or none of it.
    pub fn pay(&mut self, contract_id: u64, amount: i64, day: i64, description: &str) -> Result<i64> {
        let tx = self.conn.transaction()?;
        let credit = pay_in(&tx, None, contract_id, amount, day, description)?;
        tx.commit()?;
        Ok(credit)
    }

    /// Undoes an actual payment: takes its parts back off the due payments,
    /// moves the balance back and removes the record. All or nothing.
    pub fn undo_payment(&mut self, id: u64) -> Result<()> {
        let tx = self.conn.transaction()?;
        undo_in(&tx, id)?;
        tx.commit()?;
        Ok(())
    }

    /// Corrects an actual payment: undoes it and records it again with the
    /// new details under the same number. Returns the unallocated credit.
    /// If either step is refused, nothing is changed.
    pub fn replace_payment(
        &mut self,
        id: u64,
        contract_id: u64,
        amount: i64,
        day: i64,
        description: &str,
    ) -> Result<i64> {
        let tx = self.conn.transaction()?;
        undo_in(&tx, id)?;
        let credit = pay_in(&tx, Some(id), contract_id, amount, day, description)?;
        tx.commit()?;
        Ok(credit)
    }

    /// Writes a complete copy of the database to `path`, replacing any file there.
    pub fn backup(&self, path: &Path) -> Result<()> {
        if path.exists() {
            std::fs::remove_file(path).map_err(|e| Error::File(e.to_string()))?;
        }
        let path = path.to_str().ok_or(Error::File("the file name is not valid text".into()))?;
        self.conn.execute("VACUUM INTO ?1", [path])?;
        Ok(())
    }

    /// The recorded actual payments, oldest first.
    pub fn payments(&self) -> Result<Vec<ActualPayment>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, contract_id, amount_cents, day, credit_cents, description, parts_known
             FROM actual_payments ORDER BY day, id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ActualPayment {
                id: r.get::<_, i64>(0)? as u64,
                contract_id: r.get::<_, i64>(1)? as u64,
                amount: r.get(2)?,
                day: r.get(3)?,
                credit: r.get(4)?,
                description: r.get(5)?,
                can_undo: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

fn checked_dues(tx: &Transaction) -> Result<Vec<DuePayment>> {
    Ok(load_dues(tx)?.into_iter().map(|s| s.due).collect())
}

fn move_balance(tx: &Transaction, by: i64) -> Result<()> {
    let balance: i64 = tx.query_row("SELECT balance_cents FROM account", [], |r| r.get(0))?;
    let balance = balance.checked_add(by).ok_or(Error::TooLarge)?;
    tx.execute("UPDATE account SET balance_cents = ?1", [balance])?;
    Ok(())
}

/// Writes back paid amounts. The core changes nothing else about a due
/// payment when recording (R20) or undoing (R31) a payment.
fn write_paid(tx: &Transaction, before: &[DuePayment], after: &[DuePayment]) -> Result<()> {
    assert_eq!(after.len(), before.len());
    for p in after {
        let n = tx.execute(
            "UPDATE due_payments SET paid_cents = ?1 WHERE id = ?2",
            params![p.paid, p.id as i64],
        )?;
        assert_eq!(n, 1);
    }
    Ok(())
}

/// Records a payment inside a transaction, under the number `keep_id` if given.
fn pay_in(
    tx: &Transaction,
    keep_id: Option<u64>,
    contract_id: u64,
    amount: i64,
    day: i64,
    description: &str,
) -> Result<i64> {
    require_contract(tx, contract_id)?;
    let dues = checked_dues(tx)?;
    let recorded = core::record_payment(&dues, contract_id, amount);
    write_paid(tx, &dues, &recorded.dues)?;
    move_balance(tx, amount)?;
    tx.execute(
        "INSERT INTO actual_payments (id, contract_id, amount_cents, day, credit_cents, description)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![keep_id.map(|i| i as i64), contract_id as i64, amount, day, recorded.credit, description],
    )?;
    let payment_id = tx.last_insert_rowid();
    for part in &recorded.parts {
        tx.execute(
            "INSERT INTO payment_parts (payment_id, due_id, cents) VALUES (?1, ?2, ?3)",
            params![payment_id, part.due_id as i64, part.cents],
        )?;
    }
    Ok(recorded.credit)
}

/// Undoes a payment inside a transaction.
fn undo_in(tx: &Transaction, id: u64) -> Result<()> {
    let found: Option<(i64, bool)> = tx
        .query_row(
            "SELECT amount_cents, parts_known FROM actual_payments WHERE id = ?1",
            [id as i64],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((amount, parts_known)) = found else {
        return Err(Error::Refused(format!("There is no payment {id}.")));
    };
    if !parts_known {
        return Err(Error::Refused(format!(
            "Payment {id} was imported, or recorded by an earlier version of this program, so where \
             it went is not known and it cannot be undone or changed."
        )));
    }
    let parts: Vec<core::Part> = {
        let mut stmt = tx.prepare(
            "SELECT due_id, cents FROM payment_parts WHERE payment_id = ?1 ORDER BY rowid",
        )?;
        let rows = stmt.query_map([id as i64], |r| {
            Ok(core::Part { due_id: r.get::<_, i64>(0)? as u64, cents: r.get(1)? })
        })?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let dues = checked_dues(tx)?;
    let Some(after) = core::undo_payment(&dues, &parts) else {
        return Err(Error::Refused(format!(
            "Payment {id} cannot be undone: the due payments it was applied to have changed since."
        )));
    };
    write_paid(tx, &dues, &after)?;
    move_balance(tx, amount.checked_neg().ok_or(Error::TooLarge)?)?;
    tx.execute("DELETE FROM payment_parts WHERE payment_id = ?1", [id as i64])?;
    tx.execute("DELETE FROM actual_payments WHERE id = ?1", [id as i64])?;
    Ok(())
}

fn require_contract(tx: &Transaction, contract_id: u64) -> Result<()> {
    tx.query_row("SELECT 1 FROM contracts WHERE id = ?1", [contract_id as i64], |_| Ok(()))
        .optional()?
        .ok_or(Error::UnknownContract(contract_id))
}

fn load_dues(conn: &Connection) -> Result<Vec<StoredDue>> {
    let mut stmt = conn.prepare(
        "SELECT id, contract_id, amount_cents, due_day, paid_cents, description
         FROM due_payments ORDER BY due_day, id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(StoredDue {
            due: DuePayment {
                id: r.get::<_, i64>(0)? as u64,
                contract_id: r.get::<_, i64>(1)? as u64,
                amount: r.get(2)?,
                due_day: r.get(3)?,
                paid: r.get(4)?,
            },
            description: r.get(5)?,
        })
    })?;
    let stored: Vec<StoredDue> = rows.collect::<rusqlite::Result<_>>()?;
    let dues: Vec<DuePayment> = stored.iter().map(|s| s.due.clone()).collect();
    if core::check(&dues) {
        Ok(stored)
    } else {
        Err(Error::Inconsistent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rent on days 10, 40 and 70; a salary on day 27; balance 1000.00.
    fn sample() -> Store {
        let mut s = Store::in_memory();
        s.set_balance(100_000).unwrap();
        let rent = s.add_contract("Rent").unwrap();
        let salary = s.add_contract("Salary").unwrap();
        s.add_due(rent, -50_000, 10, "January").unwrap();
        s.add_due(salary, 250_000, 27, "").unwrap();
        s.add_due(rent, -50_000, 40, "February").unwrap();
        s.add_due(rent, -50_000, 70, "March").unwrap();
        s
    }

    #[test]
    fn new_database_is_empty() {
        let s = Store::in_memory();
        assert_eq!(s.balance().unwrap(), 0);
        assert!(s.dues().unwrap().is_empty());
        assert_eq!(s.forecast(1_000).unwrap(), 0);
    }

    #[test]
    fn forecast_reads_stored_data() {
        let s = sample();
        assert_eq!(s.forecast(9).unwrap(), 100_000);
        assert_eq!(s.forecast(10).unwrap(), 50_000);
        assert_eq!(s.forecast(27).unwrap(), 300_000);
        assert_eq!(s.forecast(70).unwrap(), 200_000);
    }

    #[test]
    fn paying_updates_dues_balance_and_history_together() {
        let mut s = sample();
        let before = s.forecast(70).unwrap();
        assert_eq!(s.pay(1, -70_000, 12, "bank transfer").unwrap(), 0);

        assert_eq!(s.balance().unwrap(), 30_000);
        let paid: Vec<(u64, i64)> = s.dues().unwrap().iter().map(|p| (p.id, p.paid)).collect();
        assert_eq!(paid, vec![(1, -50_000), (2, 0), (3, -20_000), (4, 0)]);
        assert_eq!(s.forecast(70).unwrap(), before);

        let h = s.payments().unwrap();
        assert_eq!(h.len(), 1);
        assert_eq!((h[0].contract_id, h[0].amount, h[0].day, h[0].credit), (1, -70_000, 12, 0));
        assert_eq!(h[0].description, "bank transfer");

        // Descriptions and terms are untouched.
        let d = s.stored_dues().unwrap();
        assert_eq!(d[2].description, "February");
        assert_eq!((d[2].due.amount, d[2].due.due_day, d[2].due.contract_id), (-50_000, 40, 1));
    }

    #[test]
    fn recurring_due_payments_are_added_together_or_not_at_all() {
        let mut s = sample();
        let before = s.stored_dues().unwrap().len();
        let forecast_before = s.forecast(100_000).unwrap();
        let start = Date { year: 2027, month: 1, day: 31 };
        let new = s.add_recurring(1, -50_000, start, Every::Months(1), 12, "Rent 2027").unwrap();
        assert_eq!(new.len(), 12);
        let stored = s.stored_dues().unwrap();
        assert_eq!(stored.len(), before + 12);
        let added: Vec<_> = stored.iter().filter(|d| d.description == "Rent 2027").collect();
        assert_eq!(added.len(), 12);
        assert!(added.iter().all(|d| d.due.contract_id == 1 && d.due.amount == -50_000 && d.due.paid == 0));
        assert_eq!(Date::from_day(added[1].due.due_day).to_string(), "2027-02-28");
        assert_eq!(Date::from_day(added[11].due.due_day).to_string(), "2027-12-31");
        assert_eq!(s.forecast(100_000).unwrap(), forecast_before - 12 * 50_000);

        // Refused entries store nothing.
        let n = stored.len();
        let bad = Date { year: 2027, month: 2, day: 30 };
        assert!(matches!(s.add_recurring(1, -100, bad, Every::Months(1), 3, ""), Err(Error::Refused(_))));
        assert!(matches!(s.add_recurring(1, -100, start, Every::Months(0), 3, ""), Err(Error::Refused(_))));
        assert!(matches!(s.add_recurring(1, -100, start, Every::Days(1), 0, ""), Err(Error::Refused(_))));
        assert!(matches!(s.add_recurring(1, -100, start, Every::Days(1), MAX_RECURRING + 1, ""), Err(Error::Refused(_))));
        assert!(matches!(s.add_recurring(9, -100, start, Every::Days(1), 2, ""), Err(Error::UnknownContract(9))));
        assert_eq!(s.stored_dues().unwrap().len(), n);
    }

    #[test]
    fn data_of_the_earlier_app_is_imported_all_or_nothing() {
        use crate::import::{read, tests::old_file};
        let path = old_file("store", "");
        let old = read(&path).unwrap();
        let mut s = Store::in_memory();
        s.set_balance(12_345).unwrap();
        s.import(&old, &[2]).unwrap();
        assert_eq!(s.balance().unwrap(), 12_345);
        let names: Vec<_> = s.contracts().unwrap().into_iter().map(|c| (c.id, c.description)).collect();
        assert_eq!(names, vec![(1, "Tenant".to_string()), (2, "Cleaner".to_string())]);
        let dues = s.dues().unwrap();
        assert_eq!((dues[0].id, dues[0].amount, dues[0].paid), (1, 50_000, 20_000));
        assert_eq!((dues[1].id, dues[1].amount, dues[1].paid), (2, -8_010, 0));
        let pays = s.payments().unwrap();
        assert_eq!(pays.len(), 2);
        assert!(pays.iter().all(|p| !p.can_undo && p.credit == 0));
        assert!(pays.iter().any(|p| p.id == 2 && p.amount == -1_999));
        assert!(matches!(s.undo_payment(1), Err(Error::Refused(_))));
        // The program goes on working with the imported data.
        assert_eq!(s.forecast(100_000).unwrap(), 12_345 + 30_000 - 8_010);
        assert_eq!(s.pay(1, 30_000, 20_600, "rest").unwrap(), 0);
        assert_eq!(s.add_due(2, -100, 20_700, "").unwrap().id, 3);

        // Not into a database that is in use.
        assert!(matches!(s.import(&old, &[]), Err(Error::Refused(_))));
        std::fs::remove_file(path).unwrap();

        // An overpaid due payment is refused by the core and nothing is stored.
        let path = old_file("overpaid", "INSERT INTO due_payments VALUES (3, 1, 5.0, '2025-02-03', 6.0, 0, NULL);");
        let old = read(&path).unwrap();
        let mut s = Store::in_memory();
        assert!(matches!(s.import(&old, &[]), Err(Error::Refused(_))));
        assert!(s.is_empty().unwrap());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn credit_is_recorded_with_the_payment() {
        let mut s = sample();
        assert_eq!(s.pay(1, -170_000, 12, "").unwrap(), -20_000);
        assert_eq!(s.payments().unwrap()[0].credit, -20_000);
        assert_eq!(s.balance().unwrap(), -70_000);
    }

    #[test]
    fn unknown_contract_changes_nothing() {
        let mut s = sample();
        assert!(matches!(s.pay(9, -100, 1, ""), Err(Error::UnknownContract(9))));
        assert!(matches!(s.add_due(9, -100, 1, ""), Err(Error::UnknownContract(9))));
        assert_eq!(s.balance().unwrap(), 100_000);
        assert_eq!(s.dues().unwrap().len(), 4);
        assert!(s.payments().unwrap().is_empty());
    }

    #[test]
    fn balance_overflow_changes_nothing() {
        let mut s = sample();
        s.set_balance(i64::MAX).unwrap();
        assert!(matches!(s.pay(2, 1, 1, ""), Err(Error::TooLarge)));
        assert_eq!(s.dues().unwrap().iter().map(|p| p.paid).sum::<i64>(), 0);
        assert!(s.payments().unwrap().is_empty());
    }

    #[test]
    fn data_survives_reopening_and_tampered_data_is_refused() {
        let dir = std::env::temp_dir().join(format!("pp-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.db");
        let _ = std::fs::remove_file(&path);
        {
            let mut s = Store::open(&path).unwrap();
            s.set_balance(5_000).unwrap();
            let c = s.add_contract("Rent").unwrap();
            s.add_due(c, -50_000, 10, "").unwrap();
            s.pay(c, -10_000, 3, "").unwrap();
        }
        {
            let s = Store::open(&path).unwrap();
            assert_eq!(s.balance().unwrap(), -5_000);
            assert_eq!(s.dues().unwrap()[0].paid, -10_000);
        }
        // Someone edits the file by hand and overpays the due payment.
        Connection::open(&path)
            .unwrap()
            .execute("UPDATE due_payments SET paid_cents = -60000", [])
            .unwrap();
        assert!(matches!(Store::open(&path), Err(Error::Inconsistent)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn deleting_a_due_payment_needs_it_unpaid() {
        let mut s = sample();
        s.pay(1, -70_000, 12, "").unwrap(); // pays #1 fully and #3 partly
        assert!(matches!(s.delete_due(1), Err(Error::Refused(_))));
        assert!(matches!(s.delete_due(3), Err(Error::Refused(_))));
        assert!(matches!(s.delete_due(9), Err(Error::Refused(_))));
        assert_eq!(s.dues().unwrap().len(), 4);

        let before = s.forecast(70).unwrap();
        s.delete_due(4).unwrap();
        let ids: Vec<u64> = s.dues().unwrap().iter().map(|p| p.id).collect();
        assert_eq!(ids, vec![1, 2, 3]);
        assert_eq!(s.forecast(70).unwrap(), before + 50_000);
        assert_eq!(s.balance().unwrap(), 30_000);
    }

    #[test]
    fn editing_a_due_payment_keeps_what_was_paid() {
        let mut s = sample();
        s.pay(1, -70_000, 12, "").unwrap(); // #3 has -200.00 paid
        assert!(matches!(s.edit_due(3, -10_000, 40, None), Err(Error::Refused(_))));
        assert!(matches!(s.edit_due(3, 50_000, 40, None), Err(Error::Refused(_))));
        assert!(matches!(s.edit_due(9, -1, 40, None), Err(Error::Refused(_))));
        assert_eq!(s.stored_dues().unwrap()[2].due.amount, -50_000);

        let p = s.edit_due(3, -45_000, 41, None).unwrap();
        assert_eq!((p.id, p.contract_id, p.amount, p.due_day, p.paid), (3, 1, -45_000, 41, -20_000));
        assert_eq!(s.stored_dues().unwrap()[2].description, "February"); // kept
        s.edit_due(3, -45_000, 41, Some("Feb")).unwrap();
        let d = s.stored_dues().unwrap();
        assert_eq!(d[2].description, "Feb");
        assert_eq!(d[2].due, p);
        assert_eq!(d[0].due.paid, -50_000); // others untouched
        assert_eq!(s.payments().unwrap().len(), 1);
    }

    #[test]
    fn contracts_can_be_renamed_and_deleted_only_when_unused() {
        let mut s = sample();
        s.rename_contract(1, "Flat rent").unwrap();
        assert_eq!(s.contracts().unwrap()[0].description, "Flat rent");
        assert!(matches!(s.rename_contract(9, "x"), Err(Error::UnknownContract(9))));

        assert!(matches!(s.delete_contract(2), Err(Error::Refused(_)))); // has a due payment
        let spare = s.add_contract("Spare").unwrap();
        s.delete_contract(spare).unwrap();
        assert_eq!(s.contracts().unwrap().len(), 2);
        assert!(matches!(s.delete_contract(spare), Err(Error::UnknownContract(_))));

        // A contract with only a recorded payment is still in use.
        let gift = s.add_contract("Gift").unwrap();
        s.pay(gift, 1_000, 5, "").unwrap();
        assert!(matches!(s.delete_contract(gift), Err(Error::Refused(_))));
    }

    #[test]
    fn undoing_a_payment_restores_dues_and_balance() {
        let mut s = sample();
        let dues = s.dues().unwrap();
        s.pay(1, -70_000, 12, "typo").unwrap();
        s.pay(2, 100_000, 13, "advance").unwrap();

        s.undo_payment(1).unwrap();
        assert_eq!(s.balance().unwrap(), 200_000);
        let paid: Vec<(u64, i64)> = s.dues().unwrap().iter().map(|p| (p.id, p.paid)).collect();
        assert_eq!(paid, vec![(1, 0), (2, 100_000), (3, 0), (4, 0)]);
        let left = s.payments().unwrap();
        assert_eq!((left.len(), left[0].id), (1, 2));

        assert!(matches!(s.undo_payment(1), Err(Error::Refused(_)))); // already gone
        s.undo_payment(2).unwrap();
        assert_eq!(s.dues().unwrap(), dues);
        assert_eq!(s.balance().unwrap(), 100_000);
        assert!(s.payments().unwrap().is_empty());

        // With nothing paid any more, the due payments can be deleted.
        s.delete_due(1).unwrap();
    }

    #[test]
    fn undo_includes_credit_and_payments_without_parts() {
        let mut s = sample();
        assert_eq!(s.pay(1, -170_000, 12, "").unwrap(), -20_000);
        assert_eq!(s.pay(1, 500, 12, "wrong direction").unwrap(), 500); // all credit
        s.undo_payment(2).unwrap();
        s.undo_payment(1).unwrap();
        assert_eq!(s.balance().unwrap(), 100_000);
        assert!(s.dues().unwrap().iter().all(|p| p.paid == 0));
    }

    #[test]
    fn correcting_a_payment_keeps_its_number_and_is_all_or_nothing() {
        let mut s = sample();
        s.pay(1, -70_000, 12, "typo").unwrap();
        assert_eq!(s.replace_payment(1, 1, -50_000, 11, "fixed").unwrap(), 0);
        assert_eq!(s.balance().unwrap(), 50_000);
        let paid: Vec<i64> = s.dues().unwrap().iter().map(|p| p.paid).collect();
        assert_eq!(paid, vec![-50_000, 0, 0, 0]);
        let h = s.payments().unwrap();
        assert_eq!((h.len(), h[0].id, h[0].amount, h[0].day), (1, 1, -50_000, 11));
        assert_eq!(h[0].description, "fixed");

        // Moving it to a contract that does not exist is refused, and the undo is rolled back.
        assert!(matches!(s.replace_payment(1, 9, -50_000, 11, ""), Err(Error::UnknownContract(9))));
        assert_eq!(s.balance().unwrap(), 50_000);
        assert_eq!(s.dues().unwrap()[0].paid, -50_000);
        assert_eq!(s.payments().unwrap().len(), 1);

        // It can move to another contract.
        s.replace_payment(1, 2, 50_000, 11, "").unwrap();
        let paid: Vec<i64> = s.dues().unwrap().iter().map(|p| p.paid).collect();
        assert_eq!(paid, vec![0, 50_000, 0, 0]);
        assert_eq!(s.balance().unwrap(), 150_000);
    }

    #[test]
    fn undo_is_refused_when_the_due_payment_changed_underneath() {
        let mut s = sample();
        s.pay(1, -30_000, 12, "first").unwrap(); // -300.00 on due payment 1
        s.pay(1, -20_000, 13, "second").unwrap(); // -200.00 on due payment 1
        // Tamper: someone lowers the paid amount by hand; the data is still consistent.
        s.conn.execute("UPDATE due_payments SET paid_cents = -10000 WHERE id = 1", []).unwrap();
        assert!(matches!(s.undo_payment(1), Err(Error::Refused(_))));
        assert_eq!(s.balance().unwrap(), 50_000);
        assert_eq!(s.payments().unwrap().len(), 2);
    }

    #[test]
    fn older_databases_are_upgraded_and_their_payments_cannot_be_undone() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE account (id INTEGER PRIMARY KEY CHECK (id = 1), balance_cents INTEGER NOT NULL);
             INSERT INTO account VALUES (1, 30000);
             CREATE TABLE contracts (id INTEGER PRIMARY KEY CHECK (id > 0), description TEXT NOT NULL);
             INSERT INTO contracts VALUES (1, 'Rent');
             CREATE TABLE due_payments (id INTEGER PRIMARY KEY CHECK (id > 0),
                 contract_id INTEGER NOT NULL REFERENCES contracts(id), amount_cents INTEGER NOT NULL,
                 due_day INTEGER NOT NULL, paid_cents INTEGER NOT NULL, description TEXT NOT NULL DEFAULT '');
             INSERT INTO due_payments VALUES (1, 1, -50000, 10, -20000, '');
             CREATE TABLE actual_payments (id INTEGER PRIMARY KEY CHECK (id > 0),
                 contract_id INTEGER NOT NULL REFERENCES contracts(id), amount_cents INTEGER NOT NULL,
                 day INTEGER NOT NULL, credit_cents INTEGER NOT NULL, description TEXT NOT NULL DEFAULT '');
             INSERT INTO actual_payments VALUES (1, 1, -20000, 5, 0, 'old');
             PRAGMA user_version = 1;",
        )
        .unwrap();
        let mut s = Store::prepare(conn).unwrap();
        assert_eq!(s.payments().unwrap().len(), 1);
        assert!(matches!(s.undo_payment(1), Err(Error::Refused(_))));
        assert_eq!(s.balance().unwrap(), 30_000);

        // New payments in the upgraded database can be undone.
        s.pay(1, -10_000, 6, "").unwrap();
        s.undo_payment(2).unwrap();
        assert_eq!(s.dues().unwrap()[0].paid, -20_000);
    }

    #[test]
    fn backup_is_a_complete_copy() {
        let dir = std::env::temp_dir().join(format!("pp-backup-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("copy.db");
        std::fs::write(&path, "old file").unwrap();
        let mut s = sample();
        s.pay(1, -70_000, 12, "").unwrap();
        s.backup(&path).unwrap();
        let copy = Store::open(&path).unwrap();
        assert_eq!(copy.balance().unwrap(), s.balance().unwrap());
        assert_eq!(copy.dues().unwrap(), s.dues().unwrap());
        assert_eq!(copy.payments().unwrap().len(), 1);
        assert_eq!(copy.contracts().unwrap().len(), 2);
        drop(copy); // Windows does not delete a file that is still open.
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn foreign_files_are_refused() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE other (x)").unwrap();
        assert!(matches!(Store::prepare(conn), Err(Error::NotOurs(_))));
    }
}
