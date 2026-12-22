//! Safe wrapper around the proved Lean core.
//!
//! Amounts are whole cents: positive is money in, negative is money out.
//! Days are whole day numbers.

use std::ffi::c_void;
use std::sync::Once;

type LeanObj = *mut c_void;

extern "C" {
    fn lean_initialize_runtime_module();
    fn lean_io_mark_end_initialization();
    fn initialize_ProvedPayments_ProvedPayments(builtin: u8) -> LeanObj;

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
}

static INIT: Once = Once::new();

fn init() {
    INIT.call_once(|| unsafe {
        lean_initialize_runtime_module();
        initialize_ProvedPayments_ProvedPayments(1);
        lean_io_mark_end_initialization();
    });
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
}

/// Record a payment of `amount` under `contract_id`. It is applied to that
/// contract's due payments in due-date order; excess carries over to the next.
pub fn record_payment(dues: &[DuePayment], contract_id: u64, amount: i64) -> Recorded {
    let l = LeanDues::new(dues);
    let after = LeanDues(unsafe { pp_record_payment_dues(l.lend(), contract_id, amount) });
    let credit = unsafe { pp_record_payment_credit(l.lend(), contract_id, amount) };
    Recorded { dues: after.to_vec(), credit }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(record_payment(&[], 1, 500), Recorded { dues: vec![], credit: 500 });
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
    fn paying_keeps_the_final_forecast() {
        let d = sample();
        let before = forecast(100_000, &d, 1_000);
        let r = record_payment(&d, 1, -40_000);
        assert_eq!(forecast(100_000 - 40_000, &r.dues, 1_000), before + r.credit);
    }
}
