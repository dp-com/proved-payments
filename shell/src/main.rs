#[allow(dead_code)] // the shell does not call every core function yet
mod core;
mod store;

use core::Date;
use std::path::PathBuf;
use store::Store;

const USAGE: &str = "\
Usage: proved_payments_shell [--db FILE] COMMAND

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

/// Formats whole cents, e.g. -50000 as "-500.00".
fn money(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let a = cents.unsigned_abs();
    format!("{sign}{}.{:02}", a / 100, a % 100)
}

/// Reads an amount such as "-500", "2500.5" or "+12.34" as whole cents.
fn parse_money(s: &str) -> Option<i64> {
    let (negative, body) = match s.as_bytes().first()? {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    let (whole, frac) = body.split_once('.').unwrap_or((body, ""));
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(frac) || frac.len() > 2 {
        return None;
    }
    if body.contains('.') && frac.is_empty() {
        return None;
    }
    let frac_cents: i64 = match frac.len() {
        0 => 0,
        1 => frac.parse::<i64>().ok()? * 10,
        _ => frac.parse().ok()?,
    };
    let cents = whole.parse::<i64>().ok()?.checked_mul(100)?.checked_add(frac_cents)?;
    Some(if negative { -cents } else { cents })
}

fn amount(s: &str) -> Result<i64, String> {
    parse_money(s).ok_or(format!("`{s}` is not an amount like 2500.00 or -500.00"))
}

fn day(s: &str) -> Result<i64, String> {
    Date::parse(s)
        .and_then(Date::to_day)
        .ok_or(format!("`{s}` is not a date that exists, written as YYYY-MM-DD"))
}

fn contract(s: &str) -> Result<u64, String> {
    s.parse().map_err(|_| format!("`{s}` is not a contract number"))
}

fn run(args: &[String]) -> Result<(), String> {
    let (db, args) = match args {
        [flag, path, rest @ ..] if flag == "--db" => (PathBuf::from(path), rest),
        _ => (PathBuf::from("proved_payments.db"), args),
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if args.is_empty() || matches!(args[0], "help" | "--help" | "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let e = |e: store::Error| e.to_string();
    let mut s = Store::open(&db).map_err(e)?;
    match args.as_slice() {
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(message) = run(&args) {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_text() {
        assert_eq!(parse_money("2500.00"), Some(250_000));
        assert_eq!(parse_money("-500"), Some(-50_000));
        assert_eq!(parse_money("+12.5"), Some(1_250));
        assert_eq!(parse_money("0.07"), Some(7));
        assert_eq!(parse_money("-0.07"), Some(-7));
        for bad in ["", "-", "12.", ".5", "1.234", "1,50", "1e3", "12.-5", "99999999999999999999"] {
            assert_eq!(parse_money(bad), None, "{bad}");
        }
        assert_eq!(money(-7), "-0.07");
        assert_eq!(money(250_000), "2500.00");
        assert_eq!(money(i64::MIN), "-92233720368547758.08");
    }
}
