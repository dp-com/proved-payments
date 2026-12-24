//! Command-line interface.

use crate::core::Date;
use crate::import;
use crate::store::{self, Store};
use crate::text::{amount, date, day, every, money};
use std::path::Path;

const USAGE: &str = "\
Usage: proved_payments_shell [--db FILE] [COMMAND]

Without a command, the window opens.

  balance                              show today's balance
  balance AMOUNT                       set today's real balance
  contract DESCRIPTION                 add a contract
  contract rename CONTRACT DESCRIPTION rename a contract
  contract delete CONTRACT             delete a contract that is not in use
  contracts                            list contracts
  due CONTRACT AMOUNT DATE [NOTE]      add a due payment
  due repeat CONTRACT AMOUNT DATE COUNT EVERY [NOTE]
                                       add COUNT due payments, the first on DATE
  due edit ID AMOUNT DATE [NOTE]       change a due payment's amount and date
  due delete ID                        delete a due payment nothing was paid on
  dues                                 list due payments
  pay CONTRACT AMOUNT DATE [NOTE]      record an actual payment
  pay undo ID                          undo an actual payment
  pay edit ID CONTRACT AMOUNT DATE [NOTE]
                                       correct an actual payment
  payments                             list actual payments
  forecast DATE...                     expected balance at the end of each date
  import FILE                          show what a database of the earlier app holds
  import FILE DIRECTION...             import it into an empty database; give `in`
                                       or `out` for each contract, in the order shown

AMOUNT is like 2500.00 (money in) or -500.00 (money out). DATE is YYYY-MM-DD.
CONTRACT is the number shown by `contracts`.
EVERY is day, week, month or year, or with a number in front: 2weeks, 3months.
A monthly payment on the 31st falls on the last day of shorter months.
The database is proved_payments.db in the current directory unless --db is given.";

/// What a database of the earlier app holds, as text.
pub fn import_summary(old: &import::OldData) -> String {
    let mut lines = vec![format!("{:>4}  {:<28}  {:>12}  {:>15}", "no.", "contract", "due payments", "actual payments")];
    for c in &old.contracts {
        lines.push(format!(
            "{:>4}  {:<28}  {:>12}  {:>15}",
            c.id,
            c.description,
            old.dues.iter().filter(|d| d.contract_id == c.id).count(),
            old.payments.iter().filter(|p| p.contract_id == c.id).count()
        ));
    }
    for (table, rows) in &old.ignored {
        lines.push(format!("Not imported: table `{table}` ({rows} rows), which this program has no use for."));
    }
    lines.join("\n")
}

fn contract(s: &str) -> Result<u64, String> {
    s.parse().map_err(|_| format!("`{s}` is not a contract number"))
}

fn number(s: &str) -> Result<u64, String> {
    s.parse().map_err(|_| format!("`{s}` is not a number from the list"))
}

pub fn run(db: &Path, args: &[&str]) -> Result<(), String> {
    if matches!(args[0], "help" | "--help" | "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let e = |e: store::Error| e.to_string();
    let mut s = Store::open(db).map_err(e)?;
    match args {
        ["balance"] => println!("{}", money(s.balance().map_err(e)?)),
        ["balance", a] => {
            s.set_balance(amount(a)?).map_err(e)?;
            println!("Balance today: {}", money(s.balance().map_err(e)?));
        }
        ["contract", "rename", c, description] => {
            s.rename_contract(contract(c)?, description).map_err(e)?;
            println!("Contract {c}: {description}");
        }
        ["contract", "delete", c] => {
            s.delete_contract(contract(c)?).map_err(e)?;
            println!("Deleted contract {c}.");
        }
        ["due", "edit", id, a, d, note @ ..] if note.len() <= 1 => {
            let p = s.edit_due(number(id)?, amount(a)?, day(d)?, note.first().copied()).map_err(e)?;
            println!("Due payment {}: {} on {}", p.id, money(p.amount), Date::from_day(p.due_day));
        }
        ["due", "repeat", c, a, d, count, ev, note @ ..] if note.len() <= 1 => {
            let note = note.first().copied().unwrap_or("");
            let count: u64 = count.parse().map_err(|_| format!("`{count}` is not a number of payments"))?;
            let new = s.add_recurring(contract(c)?, amount(a)?, date(d)?, every(ev)?, count, note).map_err(e)?;
            for p in &new {
                println!("Due payment {}: {} on {}", p.id, money(p.amount), Date::from_day(p.due_day));
            }
        }
        ["due", "delete", id] => {
            s.delete_due(number(id)?).map_err(e)?;
            println!("Deleted due payment {id}.");
        }
        ["contract", description] => {
            let id = s.add_contract(description).map_err(e)?;
            println!("Contract {id}: {description}");
        }
        ["contracts"] => {
            for c in s.contracts().map_err(e)? {
                println!("{:>4}  {}", c.id, c.description);
            }
        }
        ["due", c, a, d, note @ ..] if note.len() <= 1 => {
            let note = note.first().copied().unwrap_or("");
            let p = s.add_due(contract(c)?, amount(a)?, day(d)?, note).map_err(e)?;
            println!("Due payment {}: {} on {}", p.id, money(p.amount), Date::from_day(p.due_day));
        }
        ["dues"] => {
            println!("{:>4}  {:>8}  {:<10}  {:>12}  {:>12}  {:>12}  note", "id", "contract", "due", "amount", "paid", "unpaid");
            for p in s.stored_dues().map_err(e)? {
                let d = &p.due;
                println!(
                    "{:>4}  {:>8}  {:<10}  {:>12}  {:>12}  {:>12}  {}",
                    d.id, d.contract_id, Date::from_day(d.due_day).to_string(),
                    money(d.amount), money(d.paid), money(d.amount - d.paid), p.description
                );
            }
        }
        ["pay", "undo", id] => {
            s.undo_payment(number(id)?).map_err(e)?;
            println!("Undid payment {id}. Balance today: {}", money(s.balance().map_err(e)?));
        }
        ["pay", "edit", id, c, a, d, note @ ..] if note.len() <= 1 => {
            let note = note.first().copied().unwrap_or("");
            let credit =
                s.replace_payment(number(id)?, contract(c)?, amount(a)?, day(d)?, note).map_err(e)?;
            println!("Corrected payment {id}. Balance today: {}", money(s.balance().map_err(e)?));
            if credit != 0 {
                println!("Not applied to any due payment (unallocated credit): {}", money(credit));
            }
        }
        ["pay", c, a, d, note @ ..] if note.len() <= 1 => {
            let note = note.first().copied().unwrap_or("");
            let credit = s.pay(contract(c)?, amount(a)?, day(d)?, note).map_err(e)?;
            println!("Recorded. Balance today: {}", money(s.balance().map_err(e)?));
            if credit != 0 {
                println!("Not applied to any due payment (unallocated credit): {}", money(credit));
            }
        }
        ["payments"] => {
            println!("{:>4}  {:>8}  {:<10}  {:>12}  {:>12}  note", "id", "contract", "date", "amount", "credit");
            for p in s.payments().map_err(e)? {
                println!(
                    "{:>4}  {:>8}  {:<10}  {:>12}  {:>12}  {}",
                    p.id, p.contract_id, Date::from_day(p.day).to_string(),
                    money(p.amount), money(p.credit), p.description
                );
            }
        }
        ["import", file] => {
            let old = import::read(Path::new(file))?;
            println!("{}", import_summary(&old));
            println!("Nothing was imported. To import, give a direction for each contract, for example:");
            println!("  import {file}{}", " in".repeat(old.contracts.len()));
        }
        ["import", file, directions @ ..] => {
            let old = import::read(Path::new(file))?;
            if directions.len() != old.contracts.len() {
                return Err(format!(
                    "The file has {} contracts, so {} directions are needed.\n\n{}",
                    old.contracts.len(),
                    old.contracts.len(),
                    import_summary(&old)
                ));
            }
            let mut money_out = vec![];
            for (c, direction) in old.contracts.iter().zip(directions) {
                match *direction {
                    "out" => money_out.push(c.id),
                    "in" => {}
                    other => return Err(format!("`{other}` is not a direction; write in or out")),
                }
            }
            s.import(&old, &money_out).map_err(e)?;
            println!(
                "Imported {} contracts, {} due payments and {} actual payments.",
                old.contracts.len(),
                old.dues.len(),
                old.payments.len()
            );
            println!("The balance was not changed: set today's real balance with `balance AMOUNT`.");
        }
        ["forecast", dates @ ..] if !dates.is_empty() => {
            for d in dates {
                println!("{d}  {:>12}", money(s.forecast(day(d)?).map_err(e)?));
            }
        }
        _ => return Err(format!("unknown command\n\n{USAGE}")),
    }
    Ok(())
}
