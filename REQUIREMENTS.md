# Requirements

Each requirement is written twice: in plain language for the client, and as a
Lean theorem. The client signs off on the plain-language version. `lake build`
checks that the code satisfies every theorem.

## Sign-off

| Date | Decision |
|---|---|
| 2026-12-22 | Positive amounts are money coming in, negative amounts are money going out. |
| 2026-12-22 | The forecast starts from today's real balance and adds only the unpaid parts. |
| 2026-12-22 | Paying more than is due carries over to the same contract's next due payment. |

| 2026-12-22 | A payment in the opposite direction to what the contract expects is not applied to any due payment; all of it becomes unallocated credit. |
| 2026-12-22 | Unallocated credit is reported but not stored, and is not applied to due payments added later. |
| 2026-12-22 | Two due payments of one contract on the same day are paid in their stored order. |
| 2026-12-22 | R9 assumes no due payment is overpaid to begin with. Checking imported data against this is left for when import is built. |

R1 to R12 are signed off.

## Terms

- **Amount**: a whole number of cents. Positive is money coming into the
  account, negative is money leaving it.
- **Day**: a whole day number. The shell converts calendar dates.
- **Due payment**: an amount a contract says is due on a given day, together
  with how much of it has been paid so far.
- **Unpaid part**: the amount due minus the amount paid.
- **Forecast for a day**: today's real balance plus the unpaid part of every
  payment due on or before that day. Unpaid parts that are already overdue are
  counted too: the forecast assumes they will be paid.
- **Unallocated credit**: the part of an actual payment that could not be
  applied to any due payment of its contract.

## Forecast

| ID | Requirement | Example | Theorem |
|---|---|---|---|
| R1 | With no due payments, the forecast is today's balance. | Balance 1000.00, nothing due: forecast is 1000.00 on every day. | `forecast_nil` |
| R2 | Adding a due payment changes the forecast by exactly its unpaid part from its due day onwards, and not at all before. | Adding rent of −500.00 due on day 10, of which −200.00 is paid, lowers every forecast from day 10 on by 300.00. | `forecast_cons` |
| R3 | Before the first due day, the forecast is today's balance. | First payment due on day 10: forecast for day 9 equals the balance. | `forecast_before_first` |
| R4 | From one day to the next, the forecast changes by exactly the unpaid parts of the payments due on the new day. | Day 26 forecast 500.00, unpaid salary of 2500.00 due on day 27: day 27 forecast is 3000.00. | `forecast_step` |
| R5 | The forecast does not depend on the order in which due payments are stored. | Sorting the list differently never changes a forecast. | `forecast_perm` |
| R6 | If every due payment has been paid in full, the forecast is today's balance on every day. | Three payments, each paid exactly: forecast equals the balance. | `forecast_all_paid` |

Theorems are in `ProvedPayments/Forecast.lean`.

## Recording an actual payment

An actual payment belongs to one contract. It is applied to that contract's
due payments in due-date order, earliest first.

| ID | Requirement | Example | Theorem |
|---|---|---|---|
| R7 | No money is lost: what is added to the due payments plus the unallocated credit equals the payment. | Paying −700.00: −500.00 goes to the first rent, −200.00 to the second, credit 0.00. | `recordPayment_conserves` |
| R8 | The due payments of every other contract stay exactly as they were. | Paying rent never changes the salary entry. | `recordPayment_other_contracts` |
| R9 | A due payment is never overpaid and never paid in the wrong direction. | Rent of −500.00 never shows more than −500.00 paid, and never a positive paid amount. | `recordPayment_never_overpays` |
| R10 | Excess carries over in due-date order: a later due payment receives money only when no earlier due payment of the same contract is still owed in that direction. | The rent due on day 40 receives nothing until the rent due on day 10 is fully paid. | `sortByDue_sorted`, `recordPayment_earliest_first` |
| R11 | Unallocated credit remains only when the contract has nothing left to pay in that direction. | Paying −1700.00 against two rents of −500.00 leaves −700.00 credit and both rents fully paid. | `recordPayment_credit_only_when_settled` |
| R12 | Recording a payment does not change where the account ends up: the new balance plus everything still unpaid equals the old balance plus everything that was unpaid, apart from the unallocated credit. | Balance 1000.00 with 1500.00 of rent unpaid ends at −500.00. After paying −700.00 the balance is 300.00 with 800.00 unpaid: still −500.00. | `recordPayment_keeps_final_forecast` |

Theorems are in `ProvedPayments/Payment.lean`.

## Not covered by proofs

- The Rust shell, the window and the database.
- The boundary in `ProvedPayments/Ffi.lean` and `shell/shim.c`: results are
  returned as 64-bit integers, which wrap around above roughly 9.2 × 10¹⁸
  cents.
- Conversion between calendar dates and day numbers (not written yet).
- That stored data starts with no overpaid due payment, which R9 assumes.
- That the shell updates the balance by the payment amount when it records a
  payment. R12 states what holds if it does.
