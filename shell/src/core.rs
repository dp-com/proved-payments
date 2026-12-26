//! Safe wrapper around the proved Lean core.
//!
//! Amounts are whole cents: positive is money in, negative is money out.
//! Days are whole day numbers.

use std::ffi::c_void;
use std::sync::Once;

type LeanObj = *mut c_void;

// On Windows the core is a separate file, `pp_core.dll`, built with Lean's
// own C compiler; elsewhere it is linked into the program (see `build.rs`).
#[cfg_attr(windows, link(name = "pp_core", kind = "raw-dylib"))]
extern "C" {
    fn pp_shim_init();
    fn pp_shim_thread_init();
    fn pp_shim_inc(o: LeanObj);
    fn pp_shim_dec(o: LeanObj);

    // Every `pp_*` function below takes ownership of the list it is given.
    fn pp_dues_empty(unit: LeanObj) -> LeanObj;
    fn pp_dues_push(l: LeanObj, id: u64, contract_id: u64, amount: i64, due_day: i64, paid: i64) -> LeanObj;
    fn pp_forecast(balance: i64, l: LeanObj, day: i64) -> i64;
    fn pp_outstanding(l: LeanObj, day: i64) -> i64;
    fn pp_record_payment_dues(l: LeanObj, contract_id: u64, x: i64) -> LeanObj;
    fn pp_record_payment_credit(l: LeanObj, contract_id: u64, x: i64) -> i64;
    fn pp_dues_len(l: LeanObj) -> u64;
    fn pp_dues_id(l: LeanObj, i: u64) -> u64;
    fn pp_dues_contract(l: LeanObj, i: u64) -> u64;
    fn pp_dues_amount(l: LeanObj, i: u64) -> i64;
    fn pp_dues_due_day(l: LeanObj, i: u64) -> i64;
    fn pp_dues_paid(l: LeanObj, i: u64) -> i64;
    fn pp_dues_check(l: LeanObj) -> u8;
    fn pp_dues_add(l: LeanObj, contract_id: u64, amount: i64, due_day: i64) -> LeanObj;
    fn pp_dues_remove_ok(l: LeanObj, id: u64) -> u8;
    fn pp_dues_remove(l: LeanObj, id: u64) -> LeanObj;
    fn pp_dues_edit_ok(l: LeanObj, id: u64, amount: i64, due_day: i64) -> u8;
    fn pp_dues_edit(l: LeanObj, id: u64, amount: i64, due_day: i64) -> LeanObj;
    fn pp_recurring_ok(l: LeanObj, contract_id: u64, amount: i64, monthly: u8, y: i64, m: i64, d: i64, step: u64, count: u64) -> u8;
    fn pp_recurring_add(l: LeanObj, contract_id: u64, amount: i64, monthly: u8, y: i64, m: i64, d: i64, step: u64, count: u64) -> LeanObj;
    fn pp_payment_parts(l: LeanObj, contract_id: u64, x: i64) -> LeanObj;
    fn pp_parts_empty(unit: LeanObj) -> LeanObj;
    fn pp_parts_push(l: LeanObj, due_id: u64, cents: i64) -> LeanObj;
    fn pp_parts_len(l: LeanObj) -> u64;
    fn pp_parts_due(l: LeanObj, i: u64) -> u64;
    fn pp_parts_cents(l: LeanObj, i: u64) -> i64;
    fn pp_undo_ok(parts: LeanObj, l: LeanObj) -> u8;
    fn pp_undo(parts: LeanObj, l: LeanObj) -> LeanObj;

    fn pp_date_valid(y: i64, m: i64, d: i64) -> u8;
    fn pp_date_to_day(y: i64, m: i64, d: i64) -> i64;
    fn pp_day_year(n: i64) -> i64;
    fn pp_day_month(n: i64) -> i64;
    fn pp_day_day(n: i64) -> i64;
}

static INIT: Once = Once::new();

thread_local! {
    static THREAD_READY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Starts the Lean runtime once, and prepares each further thread that uses
/// the core. The program itself uses one thread; the tests use several.
fn init() {
    THREAD_READY.with(|ready| {
        if ready.get() {
            return;
        }
        let mut started_here = false;
        INIT.call_once(|| {
            unsafe { pp_shim_init() };
            started_here = true;
        });
        if !started_here {
            unsafe { pp_shim_thread_init() };
        }
        ready.set(true);
    });
}

/// A calendar date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}

impl Date {
    /// The day number of this date (day 0 is 1970-01-01), or `None` if the
    /// date does not exist in the calendar.
    pub fn to_day(self) -> Option<i64> {
        init();
        if unsafe { pp_date_valid(self.year, self.month, self.day) } == 1 {
            Some(unsafe { pp_date_to_day(self.year, self.month, self.day) })
        } else {
            None
        }
    }

    /// The date with the given day number.
    pub fn from_day(n: i64) -> Date {
        init();
        unsafe { Date { year: pp_day_year(n), month: pp_day_month(n), day: pp_day_day(n) } }
    }

    /// Parses `YYYY-MM-DD`. Returns `None` for bad syntax or a date that does not exist.
    pub fn parse(s: &str) -> Option<Date> {
        let mut it = s.splitn(3, '-');
        let date = Date {
            year: it.next()?.parse().ok()?,
            month: it.next()?.parse().ok()?,
            day: it.next()?.parse().ok()?,
        };
        date.to_day().map(|_| date)
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// A payment that a contract says is due.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuePayment {
    pub id: u64,
    pub contract_id: u64,
    pub amount: i64,
    pub due_day: i64,
    pub paid: i64,
}

/// An owned Lean list of due payments, released when dropped.
struct LeanDues(LeanObj);

impl LeanDues {
    fn new(dues: &[DuePayment]) -> Self {
        init();
        // Lean's `Unit` value is the boxed scalar 0, which is the pointer value 1.
        let mut l = unsafe { pp_dues_empty(1 as LeanObj) };
        for p in dues.iter().rev() {
            l = unsafe { pp_dues_push(l, p.id, p.contract_id, p.amount, p.due_day, p.paid) };
        }
        LeanDues(l)
    }

    /// A reference the callee may consume, leaving this value usable.
    fn lend(&self) -> LeanObj {
        unsafe { pp_shim_inc(self.0) };
        self.0
    }

    fn to_vec(&self) -> Vec<DuePayment> {
        let n = unsafe { pp_dues_len(self.lend()) };
        (0..n)
            .map(|i| unsafe {
                DuePayment {
                    id: pp_dues_id(self.lend(), i),
                    contract_id: pp_dues_contract(self.lend(), i),
                    amount: pp_dues_amount(self.lend(), i),
                    due_day: pp_dues_due_day(self.lend(), i),
                    paid: pp_dues_paid(self.lend(), i),
                }
            })
            .collect()
    }
}

impl Drop for LeanDues {
    fn drop(&mut self) {
        unsafe { pp_shim_dec(self.0) };
    }
}

/// The part of an actual payment that was applied to one due payment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub due_id: u64,
    pub cents: i64,
}

/// An owned Lean list of parts, released when dropped.
struct LeanParts(LeanObj);

impl LeanParts {
    fn new(parts: &[Part]) -> Self {
        init();
        let mut l = unsafe { pp_parts_empty(1 as LeanObj) };
        for p in parts.iter().rev() {
            l = unsafe { pp_parts_push(l, p.due_id, p.cents) };
        }
        LeanParts(l)
    }

    fn lend(&self) -> LeanObj {
        unsafe { pp_shim_inc(self.0) };
        self.0
    }

    fn to_vec(&self) -> Vec<Part> {
        let n = unsafe { pp_parts_len(self.lend()) };
        (0..n)
            .map(|i| unsafe {
                Part { due_id: pp_parts_due(self.lend(), i), cents: pp_parts_cents(self.lend(), i) }
            })
            .collect()
    }
}

impl Drop for LeanParts {
    fn drop(&mut self) {
        unsafe { pp_shim_dec(self.0) };
    }
}

/// Expected balance at the end of `day`: today's balance plus every unpaid
/// part due on or before `day`.
pub fn forecast(balance: i64, dues: &[DuePayment], day: i64) -> i64 {
    let l = LeanDues::new(dues);
    unsafe { pp_forecast(balance, l.lend(), day) }
}

/// Unpaid amount due on or before `day`.
pub fn outstanding(dues: &[DuePayment], day: i64) -> i64 {
    let l = LeanDues::new(dues);
    unsafe { pp_outstanding(l.lend(), day) }
}

/// Result of recording an actual payment.
#[derive(Debug, PartialEq, Eq)]
pub struct Recorded {
    /// The due payments afterwards, ordered by due day.
    pub dues: Vec<DuePayment>,
    /// The part of the payment that could not be applied to any due payment.
    pub credit: i64,
    /// How much went to which due payment.
    pub parts: Vec<Part>,
}

/// Record a payment of `amount` under `contract_id`. It is applied to that
/// contract's due payments in due-date order; excess carries over to the next.
pub fn record_payment(dues: &[DuePayment], contract_id: u64, amount: i64) -> Recorded {
    let l = LeanDues::new(dues);
    let after = LeanDues(unsafe { pp_record_payment_dues(l.lend(), contract_id, amount) });
    let credit = unsafe { pp_record_payment_credit(l.lend(), contract_id, amount) };
    let parts = LeanParts(unsafe { pp_payment_parts(l.lend(), contract_id, amount) });
    Recorded { dues: after.to_vec(), credit, parts: parts.to_vec() }
}

/// The due payments after taking the parts of a payment back off them, in
/// the order given. `None` if a due payment no longer exists or the result
/// would be inconsistent.
pub fn undo_payment(dues: &[DuePayment], parts: &[Part]) -> Option<Vec<DuePayment>> {
    let l = LeanDues::new(dues);
    let p = LeanParts::new(parts);
    if unsafe { pp_undo_ok(p.lend(), l.lend()) } != 1 {
        return None;
    }
    Some(LeanDues(unsafe { pp_undo(p.lend(), l.lend()) }).to_vec())
}

/// Whether the due payments are consistent: no two share an id, and none is
/// overpaid or paid in the wrong direction.
pub fn check(dues: &[DuePayment]) -> bool {
    let l = LeanDues::new(dues);
    unsafe { pp_dues_check(l.lend()) == 1 }
}

/// A new unpaid due payment for `dues`, under an id none of them uses.
pub fn add_due(dues: &[DuePayment], contract_id: u64, amount: i64, due_day: i64) -> DuePayment {
    let l = LeanDues::new(dues);
    let after = LeanDues(unsafe { pp_dues_add(l.lend(), contract_id, amount, due_day) });
    after.to_vec().swap_remove(0)
}

/// The due payments without the one numbered `id`. `None` if there is no
/// such due payment or something has been paid on it.
pub fn remove_due(dues: &[DuePayment], id: u64) -> Option<Vec<DuePayment>> {
    let l = LeanDues::new(dues);
    if unsafe { pp_dues_remove_ok(l.lend(), id) } != 1 {
        return None;
    }
    Some(LeanDues(unsafe { pp_dues_remove(l.lend(), id) }).to_vec())
}

/// The due payments with a new amount and due day for the one numbered `id`.
/// `None` if there is no such due payment or what has been paid on it does
/// not fit within the new amount.
pub fn edit_due(dues: &[DuePayment], id: u64, amount: i64, due_day: i64) -> Option<Vec<DuePayment>> {
    let l = LeanDues::new(dues);
    if unsafe { pp_dues_edit_ok(l.lend(), id, amount, due_day) } != 1 {
        return None;
    }
    Some(LeanDues(unsafe { pp_dues_edit(l.lend(), id, amount, due_day) }).to_vec())
}

/// How often a recurring due payment repeats.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Every {
    Days(u64),
    Weeks(u64),
    Months(u64),
    Years(u64),
}

impl Every {
    /// Whether the core counts in months (otherwise days), and the step.
    /// A week is 7 days and a year is 12 months.
    fn step(self) -> Option<(bool, u64)> {
        Some(match self {
            Every::Days(n) => (false, n),
            Every::Weeks(n) => (false, n.checked_mul(7)?),
            Every::Months(n) => (true, n),
            Every::Years(n) => (true, n.checked_mul(12)?),
        })
    }
}

/// `count` new unpaid due payments for `dues`, the first on `start` and the
/// rest following at the given interval, in date order. `None` if `start`
/// does not exist, or the interval or `count` is zero.
pub fn add_recurring(
    dues: &[DuePayment],
    contract_id: u64,
    amount: i64,
    start: Date,
    every: Every,
    count: u64,
) -> Option<Vec<DuePayment>> {
    let (monthly, step) = every.step()?;
    let monthly = monthly as u8;
    let l = LeanDues::new(dues);
    let (y, m, d) = (start.year, start.month, start.day);
    if unsafe { pp_recurring_ok(l.lend(), contract_id, amount, monthly, y, m, d, step, count) } != 1 {
        return None;
    }
    let after =
        LeanDues(unsafe { pp_recurring_add(l.lend(), contract_id, amount, monthly, y, m, d, step, count) });
    // The core puts the new due payments in front, the last one first (R35).
    let mut new = after.to_vec();
    new.truncate(count as usize);
    new.reverse();
    Some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recurring_dates_keep_the_day_of_the_month() {
        let date = |y, m, d| Date { year: y, month: m, day: d };
        let days = |start, every, count| -> Vec<String> {
            add_recurring(&[], 1, -50_000, start, every, count)
                .unwrap()
                .iter()
                .map(|p| Date::from_day(p.due_day).to_string())
                .collect()
        };
        assert_eq!(
            days(date(2027, 11, 30), Every::Months(1), 5),
            ["2027-11-30", "2027-12-30", "2028-01-30", "2028-02-29", "2028-03-30"]
        );
        assert_eq!(days(date(2027, 1, 31), Every::Months(1), 3), ["2027-01-31", "2027-02-28", "2027-03-31"]);
        assert_eq!(days(date(2028, 2, 29), Every::Years(1), 2), ["2028-02-29", "2029-02-28"]);
        assert_eq!(days(date(2027, 1, 1), Every::Weeks(2), 3), ["2027-01-01", "2027-01-15", "2027-01-29"]);
        assert_eq!(days(date(2027, 12, 31), Every::Days(1), 2), ["2027-12-31", "2028-01-01"]);

        let existing = [due(4, 1, -100, 3, -100)];
        let new = add_recurring(&existing, 2, 250_000, date(2027, 1, 27), Every::Months(3), 2).unwrap();
        assert_eq!(new.iter().map(|p| p.id).collect::<Vec<_>>(), [5, 6]);
        assert!(new.iter().all(|p| p.contract_id == 2 && p.amount == 250_000 && p.paid == 0));

        assert!(add_recurring(&[], 1, -100, date(2027, 2, 30), Every::Months(1), 3).is_none());
        assert!(add_recurring(&[], 1, -100, date(2027, 1, 1), Every::Months(0), 3).is_none());
        assert!(add_recurring(&[], 1, -100, date(2027, 1, 1), Every::Days(1), 0).is_none());
    }

    fn due(id: u64, contract_id: u64, amount: i64, due_day: i64, paid: i64) -> DuePayment {
        DuePayment { id, contract_id, amount, due_day, paid }
    }

    fn sample() -> Vec<DuePayment> {
        vec![
            due(1, 1, -50_000, 10, -50_000),
            due(2, 1, -50_000, 40, -20_000),
            due(3, 2, 250_000, 27, 0),
            due(4, 1, -50_000, 70, 0),
        ]
    }

    #[test]
    fn dates_match_published_calendar() {
        let day = |y, m, d| Date { year: y, month: m, day: d }.to_day();
        assert_eq!(day(1970, 1, 1), Some(0));
        assert_eq!(day(1969, 12, 31), Some(-1));
        assert_eq!(day(2000, 2, 29), Some(11_016));
        assert_eq!(day(2026, 12, 22), Some(20_809));
        assert_eq!(day(2026, 2, 29), None); // 2026 is not a leap year
        assert_eq!(day(1900, 2, 29), None); // century rule
        assert_eq!(day(2026, 13, 1), None);
        assert_eq!(day(2026, 4, 31), None);
    }

    #[test]
    fn dates_round_trip() {
        for n in (-800_000..800_000).step_by(37) {
            assert_eq!(Date::from_day(n).to_day(), Some(n));
        }
        assert_eq!(Date::from_day(20_809).to_string(), "2026-12-22");
        assert_eq!(Date::parse("2027-01-31"), Some(Date { year: 2027, month: 1, day: 31 }));
        assert_eq!(Date::parse("2027-02-30"), None);
        assert_eq!(Date::parse("soon"), None);
    }

    #[test]
    fn forecast_adds_only_unpaid_parts() {
        let d = sample();
        assert_eq!(forecast(100_000, &d, 0), 100_000);
        assert_eq!(forecast(100_000, &d, 10), 100_000); // payment 1 is fully paid
        assert_eq!(forecast(100_000, &d, 27), 350_000);
        assert_eq!(forecast(100_000, &d, 40), 320_000); // 300.00 of payment 2 is unpaid
        assert_eq!(forecast(100_000, &d, 1_000), 270_000);
    }

    #[test]
    fn outstanding_matches_hand_calculation() {
        let d = sample();
        assert_eq!(outstanding(&d, 10), 0);
        assert_eq!(outstanding(&d, 30), 250_000);
        assert_eq!(outstanding(&d, 45), 220_000);
    }

    #[test]
    fn empty_list() {
        assert_eq!(forecast(123, &[], 5), 123);
        assert_eq!(outstanding(&[], 5), 0);
        assert_eq!(record_payment(&[], 1, 500), Recorded { dues: vec![], credit: 500, parts: vec![] });
    }

    #[test]
    fn excess_carries_over_to_next_due_payment_of_same_contract() {
        // Stored out of date order on purpose.
        let d = vec![due(2, 1, -50_000, 40, 0), due(3, 2, 250_000, 27, 0), due(1, 1, -50_000, 10, 0)];
        let r = record_payment(&d, 1, -70_000);
        assert_eq!(r.credit, 0);
        assert_eq!(
            r.dues,
            vec![due(1, 1, -50_000, 10, -50_000), due(3, 2, 250_000, 27, 0), due(2, 1, -50_000, 40, -20_000)]
        );
    }

    #[test]
    fn what_cannot_be_applied_is_credit() {
        let d = vec![due(1, 1, -50_000, 10, 0), due(2, 1, -50_000, 40, 0)];
        let r = record_payment(&d, 1, -170_000);
        assert_eq!(r.credit, -70_000);
        assert!(r.dues.iter().all(|p| p.paid == p.amount));

        // A payment in the wrong direction is not applied at all.
        let r = record_payment(&d, 1, 300);
        assert_eq!(r.credit, 300);
        assert_eq!(r.dues, d);
    }

    #[test]
    fn check_refuses_overpaid_wrong_direction_and_duplicate_ids() {
        assert!(check(&sample()));
        assert!(check(&[]));
        assert!(!check(&[due(1, 1, -50_000, 10, -50_001)])); // overpaid
        assert!(!check(&[due(1, 1, -50_000, 10, 1)])); // wrong direction
        assert!(!check(&[due(1, 1, 50_000, 10, -1)]));
        assert!(!check(&[due(1, 1, -50_000, 10, 0), due(1, 2, 100, 11, 0)])); // same id
    }

    #[test]
    fn added_due_payment_is_unpaid_with_a_fresh_id() {
        let d = sample();
        let p = add_due(&d, 2, 250_000, 58);
        assert_eq!(p, due(5, 2, 250_000, 58, 0));
        assert_eq!(add_due(&[], 7, -100, 3), due(1, 7, -100, 3, 0));
    }

    #[test]
    fn only_unpaid_due_payments_can_be_removed() {
        let d = sample();
        assert_eq!(remove_due(&d, 1), None); // fully paid
        assert_eq!(remove_due(&d, 2), None); // partly paid
        assert_eq!(remove_due(&d, 9), None); // does not exist
        assert_eq!(remove_due(&d, 3), Some(vec![d[0].clone(), d[1].clone(), d[3].clone()]));
    }

    #[test]
    fn edits_must_keep_what_was_paid_within_the_amount() {
        let d = sample(); // #2: -500.00 due, -200.00 paid
        assert_eq!(edit_due(&d, 2, -19_999, 40), None); // less than already paid
        assert_eq!(edit_due(&d, 2, 50_000, 40), None); // direction reversed
        assert_eq!(edit_due(&d, 9, -100, 40), None);
        let after = edit_due(&d, 2, -20_000, 45).unwrap();
        assert_eq!(after[1], due(2, 1, -20_000, 45, -20_000));
        assert_eq!((&after[0], &after[2], &after[3]), (&d[0], &d[2], &d[3]));
        // The forecast moves by the change in the unpaid part.
        assert_eq!(forecast(0, &after, 1_000), forecast(0, &d, 1_000) + 30_000);
    }

    #[test]
    fn parts_say_where_a_payment_went_and_undo_takes_them_back() {
        let d = sample(); // contract 1: #1 fully paid, #2 has 300.00 unpaid, #4 has 500.00 unpaid
        let r = record_payment(&d, 1, -100_000);
        assert_eq!(r.credit, -20_000);
        assert_eq!(r.parts, vec![Part { due_id: 2, cents: -30_000 }, Part { due_id: 4, cents: -50_000 }]);

        let mut restored = undo_payment(&r.dues, &r.parts).unwrap();
        restored.sort_by_key(|p| p.id);
        assert_eq!(restored, d);

        // Not allowed: more than is paid, or a due payment that is gone.
        assert_eq!(undo_payment(&d, &r.parts), None);
        assert_eq!(undo_payment(&r.dues, &[Part { due_id: 9, cents: 0 }]), None);
        assert_eq!(undo_payment(&d, &[]), Some(d.clone()));
    }

    #[test]
    fn paying_keeps_the_final_forecast() {
        let d = sample();
        let before = forecast(100_000, &d, 1_000);
        let r = record_payment(&d, 1, -40_000);
        assert_eq!(forecast(100_000 - 40_000, &r.dues, 1_000), before + r.credit);
    }
}
