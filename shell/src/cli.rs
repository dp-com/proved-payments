//! Command-line interface.

use crate::core::Date;
use crate::store::{self, Store};
use crate::text::{amount, day, money};
use std::path::Path;

const USAGE: &str = "\
Usage: proved_payments_shell [--db FILE] [COMMAND]

Without a command, the window opens.

  balance                              show today's balance
  balance AMOUNT                       set today's real balance
  contract DESCRIPTION                 add a contract
  contracts                            list contracts
  due CONTRACT AMOUNT DATE [NOTE]      add a due payment
  dues                                 list due payments
  pay CONTRACT AMOUNT DATE [NOTE]      record an actual payment
  payments                             list actual payments
  forecast DATE...                     expected balance at the end of each date

AMOUNT is like 2500.00 (money in) or -500.00 (money out). DATE is YYYY-MM-DD.
CONTRACT is the number shown by `contracts`.
The database is proved_payments.db in the current directory unless --db is given.";

fn contract(s: &str) -> Result<u64, String> {
    s.parse().map_err(|_| format!("`{s}` is not a contract number"))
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
        ["forecast", dates @ ..] if !dates.is_empty() => {
            for d in dates {
                println!("{d}  {:>12}", money(s.forecast(day(d)?).map_err(e)?));
            }
        }
        _ => return Err(format!("unknown command\n\n{USAGE}")),
    }
    Ok(())
}
