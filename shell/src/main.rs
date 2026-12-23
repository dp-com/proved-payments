#[allow(dead_code)] // the demo does not call every core function
mod core;

use core::{Date, DuePayment};

fn money(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", cents.abs() / 100, cents.abs() % 100)
}

fn day(s: &str) -> i64 {
    Date::parse(s).and_then(Date::to_day).expect("valid date")
}

fn show(dues: &[DuePayment]) {
    for p in dues {
        println!(
            "  #{} contract {} due {}: {:>9} due, {:>9} paid",
            p.id, p.contract_id, Date::from_day(p.due_day), money(p.amount), money(p.paid)
        );
    }
}

fn forecasts(balance: i64, dues: &[DuePayment]) {
    for d in ["2026-12-31", "2027-01-10", "2027-01-27", "2027-02-10", "2027-03-10"] {
        println!("  Forecast at end of {d}: {:>9}", money(core::forecast(balance, dues, day(d))));
    }
}

fn main() {
    // Example data: rent on the 10th of three months, a salary on 27 January.
    let due = |id, contract_id, amount, date: &str| DuePayment {
        id, contract_id, amount, due_day: day(date), paid: 0,
    };
    let dues = vec![
        due(1, 1, -50_000, "2027-01-10"),
        due(2, 2, 250_000, "2027-01-27"),
        due(3, 1, -50_000, "2027-02-10"),
        due(4, 1, -50_000, "2027-03-10"),
    ];
    let balance = 100_000;
    println!("Balance today: {}", money(balance));
    show(&dues);
    forecasts(balance, &dues);

    println!("\nPay 700.00 of rent (contract 1):");
    let r = core::record_payment(&dues, 1, -70_000);
    let balance = balance - 70_000;
    println!("Balance today: {}   Unallocated credit: {}", money(balance), money(r.credit));
    show(&r.dues);
    forecasts(balance, &r.dues);
}
