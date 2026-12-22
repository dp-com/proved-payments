#[allow(dead_code)] // the demo does not call every core function
mod core;

use core::DuePayment;

fn money(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", cents.abs() / 100, cents.abs() % 100)
}

fn show(dues: &[DuePayment]) {
    for p in dues {
        println!(
            "  #{} contract {} due day {:>2}: {:>9} due, {:>9} paid",
            p.id, p.contract_id, p.due_day, money(p.amount), money(p.paid)
        );
    }
}

fn main() {
    // Example data: rent leaving on days 10, 40 and 70, a salary arriving on day 27.
    let dues = vec![
        DuePayment { id: 1, contract_id: 1, amount: -50_000, due_day: 10, paid: 0 },
        DuePayment { id: 2, contract_id: 2, amount: 250_000, due_day: 27, paid: 0 },
        DuePayment { id: 3, contract_id: 1, amount: -50_000, due_day: 40, paid: 0 },
        DuePayment { id: 4, contract_id: 1, amount: -50_000, due_day: 70, paid: 0 },
    ];
    let balance = 100_000;
    println!("Balance today: {}", money(balance));
    show(&dues);
    for day in [0, 10, 27, 40, 70] {
        println!("Forecast at end of day {day:>2}: {:>9}", money(core::forecast(balance, &dues, day)));
    }

    println!("\nPay 700.00 of rent (contract 1):");
    let r = core::record_payment(&dues, 1, -70_000);
    let balance = balance - 70_000;
    println!("Balance today: {}   Unallocated credit: {}", money(balance), money(r.credit));
    show(&r.dues);
    for day in [0, 10, 27, 40, 70] {
        println!("Forecast at end of day {day:>2}: {:>9}", money(core::forecast(balance, &r.dues, day)));
    }
}
