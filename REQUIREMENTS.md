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
| 2026-12-23 | R13 to R17 (calendar dates) are accepted as written. |
| 2026-12-23 | R18 to R22 (stored data) are accepted as written. |
| 2026-12-24 | R23 to R26 (changing and removing due payments) are accepted as written. |
| 2026-12-24 | R27 to R31 (undoing an actual payment) are accepted as written. |
| 2026-12-24 | R32 to R37 (recurring due payments) are accepted as written. |

R1 to R37 are signed off.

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

## Calendar dates

Dates follow the Gregorian calendar, including for years before it was
introduced. Every date has a day number; day 0 is 1 January 1970.

| ID | Requirement | Example | Theorem |
|---|---|---|---|
| R13 | Converting a date that exists to a day number and back gives the same date. | 2026-12-22 → 20809 → 2026-12-22. | `Date.ofDay_toDay` |
| R14 | Every day number belongs to exactly one date that exists: converting a number to a date and back gives the same number. | 11016 → 2000-02-29 → 11016. No number ever turns into 30 February. | `Date.toDay_ofDay` |
| R15 | Dates and day numbers are in the same order. | 2027-01-31 is before 2027-02-01, and its number is smaller. | `Date.before_iff_toDay_lt` |
| R16 | The day after a date that exists also exists, and its number is one more. | 2027-02-28 → 2027-03-01; 2028-02-28 → 2028-02-29; 2026-12-31 → 2027-01-01. | `Date.toDay_next` |
| R17 | Fixed points agree with the published calendar. | 1970-01-01 is day 0; 2000-02-29 is day 11016; 2026-12-22 is day 20809. | `Date.toDay_origin`, `Date.toDay_examples` |

A date exists when its month is 1 to 12 and its day is 1 to the length of that
month. February has 29 days in a leap year: a year divisible by 4, except
century years not divisible by 400.

Theorems are in `ProvedPayments/Date.lean`.

## Stored data

The database keeps the balance, the contracts, the due payments and a record
of every actual payment. Stored due payments are **consistent** when no two
have the same number and none is overpaid or paid in the wrong direction.

| ID | Requirement | Example | Theorem |
|---|---|---|---|
| R18 | Data read from the database is checked, and the check accepts exactly the consistent data. Inconsistent data is refused and nothing is changed. | A file edited by hand so that rent of −500.00 shows −600.00 paid is refused when opened. | `checkDues_iff` |
| R19 | Recording a payment keeps consistent data consistent. | After any payment, the database still opens. | `recordPayment_consistent` |
| R20 | Recording a payment adds no due payment, removes none, and changes nothing about any of them except the amount paid. | Paying rent never changes a due date, an amount due, or which contract a due payment belongs to. | `recordPayment_keeps_terms` |
| R21 | A new due payment gets a number no other due payment has. Adding it keeps consistent data consistent and leaves the existing due payments exactly as they were. | With due payments 1 to 4 stored, the next one is number 5. | `addDue_consistent` |
| R22 | A new due payment starts unpaid, and changes the forecast by exactly its amount from its due day onwards. | Adding rent of −500.00 due on 2027-04-10 lowers every forecast from that day on by 500.00. | `addDue_forecast` |

R18 removes the assumption behind R9: because every read is checked, R9 now
holds for whatever is in the database.

Theorems are in `ProvedPayments/Store.lean`.

## Changing and removing due payments

A due payment can be removed only while nothing has been paid on it, so that
no recorded money disappears. Its amount and due day can be changed; its
number, its contract and what has been paid on it cannot.

| ID | Requirement | Example | Theorem |
|---|---|---|---|
| R23 | A due payment can be removed exactly when it exists and nothing has been paid on it. | Rent with −200.00 paid cannot be removed. Rent with 0.00 paid can. | `removeDue_allowed_iff` |
| R24 | Removing a due payment keeps the data consistent, leaves every other due payment exactly as it was, leaves the total paid unchanged, and changes the forecast by exactly the removed amount from its due day onwards. | Removing unpaid rent of −500.00 due on 2027-03-10 raises every forecast from that day on by 500.00. | `removeDue_spec` |
| R25 | A due payment's amount and due day can be changed exactly when it exists and what has been paid on it fits within the new amount, in the same direction. | Rent of −500.00 with −200.00 paid can become −450.00 or −200.00, but not −150.00 and not +500.00. | `editDue_allowed_iff` |
| R26 | Changing a due payment keeps the data consistent, keeps its number, contract and paid amount, leaves every other due payment exactly as it was, and changes the forecast by exactly the difference between its old unpaid part on its old due day and its new unpaid part on its new due day. | Rent of −500.00 with −200.00 paid, changed to −450.00: unpaid goes from −300.00 to −250.00, so forecasts from its due day on rise by 50.00. | `editDue_spec` |

Theorems are in `ProvedPayments/Change.lean`.

## Undoing an actual payment

When a payment is recorded, its **parts** are stored with it: how much of it
went to which due payment. Undoing the payment takes each part back off its
due payment. Correcting a payment means undoing it and recording it again
with the new details.

| ID | Requirement | Example | Theorem |
|---|---|---|---|
| R27 | The parts account for the whole payment: the parts plus the unallocated credit equal the payment. | Paying −1700.00 against two rents of −500.00: parts −500.00 and −500.00, credit −700.00. | `paymentParts_total` |
| R28 | The parts say exactly what recording did: adding each part to its due payment gives the due payments after recording. | The stored parts of a payment of −700.00 are −500.00 on the January rent and −200.00 on the February rent, which is what was added to them. | `paymentParts_describe` |
| R29 | Undoing a payment straight after recording it is always allowed and gives back the due payments exactly as they were. | Record −7000.00 by mistake, undo it: every paid amount is what it was before. | `undoPayment_after_record` |
| R30 | A payment can be undone exactly when every due payment it was applied to still exists and taking the parts back leaves the data consistent. | If a paid amount was lowered by hand in the file, so that less is paid than the payment put there, undoing is refused and nothing changes. | `undoPayment_allowed_iff` |
| R31 | Undoing a payment keeps the data consistent, changes nothing about any due payment except the amount paid, lowers the total paid by exactly the parts, and raises the total still unpaid by the same. | Undoing a payment whose parts total −700.00 leaves 700.00 more rent unpaid. | `undoPayment_spec` |

Theorems are in `ProvedPayments/Undo.lean`.

## Recurring due payments

Many due payments can be entered at once: the same contract and amount, a
first date, how many, and an interval in days, weeks, months or years. A
week is 7 days and a year is 12 months. A schedule in months keeps the day of
the month of the first date; in a month too short for it the payment falls on
the last day of that month, and later months go back to the original day.

| ID | Requirement | Example | Theorem |
|---|---|---|---|
| R32 | The date a number of months after a date exists, lies exactly that many months later in the calendar, and has the same day of the month, or the last day of its month if that month is shorter. Zero months later is the date itself. | One month after 2027-01-31 is 2027-02-28. Two months after is 2027-03-31. One year after 2028-02-29 is 2029-02-28. | `addMonths_spec` |
| R33 | A schedule in months has exactly the number of payments asked for; each is the step times its position months after the first date; each is on a later day than the one before. | 4 payments every month from 2027-01-31: 01-31, 02-28, 03-31, 04-30. | `monthlyDays_spec` |
| R34 | A schedule in days has exactly the number of payments asked for, and each is the step times its position days after the first day. | 3 payments every 14 days from 2027-01-01: 01-01, 01-15, 01-29. | `everyDays_spec` |
| R35 | Adding the due payments of a schedule keeps consistent data consistent, leaves the existing due payments exactly as they were, and adds exactly one unpaid due payment per scheduled day, each for the given contract and amount. | 12 monthly rents of −500.00 add 12 due payments with 0.00 paid; nothing already stored changes. | `addDues_spec` |
| R36 | Adding the due payments of a schedule changes the forecast for a day by the amount, once for each scheduled day on or before it. | After adding 12 monthly rents of −500.00 from 2027-01-31, the forecast for 2027-03-01 is 1000.00 lower and the forecast for 2027-12-31 is 6000.00 lower. | `addDues_forecast` |
| R37 | A recurring entry is accepted exactly when its first date exists, its interval is at least one and it asks for at least one payment. An accepted entry adds the due payments of its schedule and nothing else. | A first date of 2027-02-30, an interval of 0, or 0 payments is refused. | `addRecurring_spec` |

Theorems are in `ProvedPayments/Recurring.lean`.

## Not covered by proofs

- The Rust shell and the window: that the window shows the numbers the core
  computed, and passes on what the user entered. The window can change stored
  data only through the operations above.
- Today's date, which comes from the computer's clock.
- The database code in `shell/src/store.rs`: that SQLite stores what it is
  given, that the shell writes back exactly what the core computed, and that
  a payment is stored completely or not at all. These are covered by tests.
- Contracts, descriptions and the record of actual payments, which the core
  does not know about. The database itself refuses a due payment or actual
  payment for a contract that does not exist. The shell refuses to delete a
  contract that still has due payments or recorded payments; renaming a
  contract or changing a note changes no number.
- That an older payment can still be undone after later changes. R29 covers
  undoing straight away; for later, R30 says when it is allowed and the core
  checks it each time. In normal use the check is expected to pass, but that
  is not proved.
- That the shell stores the parts the core reported and moves the balance
  back by the payment amount when undoing. Covered by tests.
- After undoing an older payment, a later due payment of a contract may hold
  money while an earlier one is unpaid. R10 is about how one payment is
  applied, not about the stored data at all times.
- Payments recorded before parts were stored (database format 1) cannot be
  undone.
- Reading an amount from text such as `-500.00`.
- The boundary in `ProvedPayments/Ffi.lean` and `shell/shim.c`: results are
  returned as 64-bit integers, which wrap around above roughly 9.2 × 10¹⁸
  cents.
- For recurring entries: that a week is 7 days and a year is 12 months (the
  shell multiplies), the limit of 600 due payments per entry, that the shell
  stores all the due payments the core computed or none, and that all get
  the same note. Covered by tests. Weekends and public holidays are not
  taken into account. The due payments of one entry are not linked to each
  other afterwards: each is changed or removed on its own.
- Importing from the earlier app (`shell/src/import.rs`): converting its
  amounts to whole cents and its dates to day numbers, and giving each
  contract a direction chosen by the user. A row that does not convert
  exactly stops the import. The imported due payments must pass the check of
  R18 or nothing is imported. Imported actual payments are history only:
  they do not change the balance or any due payment, and cannot be undone.
  Covered by tests.
- Reading a date from text such as `2027-01-31`, which the shell does before
  the core checks that the date exists.
- That the shell updates the balance by the payment amount when it records a
  payment. R12 states what holds if it does. A balance too large to store is
  refused.
