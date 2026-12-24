import ProvedPayments.Payment
import ProvedPayments.Date
import ProvedPayments.Undo
import ProvedPayments.Recurring

/-!
# Boundary to the shell

Functions the Rust shell calls. They only convert between machine integers
and the proved definitions; they contain no logic of their own.

Not covered by the proofs: results are converted back to 64-bit integers,
which wraps around if a balance exceeds about 9.2 × 10¹⁸ cents.

Every function takes ownership of the list it is given: after a call the
shell must not use that list again.
-/

namespace ProvedPayments.Ffi

/-- An empty list of due payments. -/
@[export pp_dues_empty]
def duesEmpty (_ : Unit) : List DuePayment := []

/-- Add one due payment to a list. -/
@[export pp_dues_push]
def duesPush (l : List DuePayment) (id contractId : UInt64)
    (amount dueDay paid : Int64) : List DuePayment :=
  { id := id.toNat, contractId := contractId.toNat, amount := amount.toInt,
    dueDay := dueDay.toInt, paid := paid.toInt } :: l

/-- Release a list the shell no longer needs. -/
@[export pp_dues_drop]
def duesDrop (_ : List DuePayment) : UInt8 := 0

@[export pp_forecast]
def forecastFfi (balance : Int64) (l : List DuePayment) (d : Int64) : Int64 :=
  (forecast balance.toInt l d.toInt).toInt64

@[export pp_outstanding]
def outstandingFfi (l : List DuePayment) (today : Int64) : Int64 :=
  (outstanding l today.toInt).toInt64

/-- The due payments after recording a payment, ordered by due day. -/
@[export pp_record_payment_dues]
def recordPaymentDues (l : List DuePayment) (contractId : UInt64) (x : Int64) :
    List DuePayment :=
  (recordPayment contractId.toNat x.toInt l).1

/-- The unallocated credit after recording a payment. -/
@[export pp_record_payment_credit]
def recordPaymentCredit (l : List DuePayment) (contractId : UInt64) (x : Int64) :
    Int64 :=
  (recordPayment contractId.toNat x.toInt l).2.toInt64

/-! Reading a list back. An index past the end reads as zero. -/

@[export pp_dues_len]
def duesLen (l : List DuePayment) : UInt64 := l.length.toUInt64

@[export pp_dues_id]
def duesId (l : List DuePayment) (i : UInt64) : UInt64 :=
  (l[i.toNat]?.map (·.id.toUInt64)).getD 0

@[export pp_dues_contract]
def duesContract (l : List DuePayment) (i : UInt64) : UInt64 :=
  (l[i.toNat]?.map (·.contractId.toUInt64)).getD 0

@[export pp_dues_amount]
def duesAmount (l : List DuePayment) (i : UInt64) : Int64 :=
  (l[i.toNat]?.map (·.amount.toInt64)).getD 0

@[export pp_dues_due_day]
def duesDueDay (l : List DuePayment) (i : UInt64) : Int64 :=
  (l[i.toNat]?.map (·.dueDay.toInt64)).getD 0

@[export pp_dues_paid]
def duesPaid (l : List DuePayment) (i : UInt64) : Int64 :=
  (l[i.toNat]?.map (·.paid.toInt64)).getD 0

/-! Stored data. -/

/-- 1 if the due payments are consistent, 0 otherwise. -/
@[export pp_dues_check]
def duesCheck (l : List DuePayment) : UInt8 := if checkDues l then 1 else 0

/-- The list with a new unpaid due payment at the front. -/
@[export pp_dues_add]
def duesAdd (l : List DuePayment) (contractId : UInt64) (amount dueDay : Int64) :
    List DuePayment :=
  addDue contractId.toNat amount.toInt dueDay.toInt l

/-! Changing and removing due payments. When the change is refused the list
is returned as it was, and the matching `_ok` function returns 0. -/

@[export pp_dues_remove_ok]
def duesRemoveOk (l : List DuePayment) (id : UInt64) : UInt8 :=
  if (removeDue id.toNat l).isSome then 1 else 0

@[export pp_dues_remove]
def duesRemove (l : List DuePayment) (id : UInt64) : List DuePayment :=
  (removeDue id.toNat l).getD l

@[export pp_dues_edit_ok]
def duesEditOk (l : List DuePayment) (id : UInt64) (amount dueDay : Int64) : UInt8 :=
  if (editDue id.toNat amount.toInt dueDay.toInt l).isSome then 1 else 0

@[export pp_dues_edit]
def duesEdit (l : List DuePayment) (id : UInt64) (amount dueDay : Int64) :
    List DuePayment :=
  (editDue id.toNat amount.toInt dueDay.toInt l).getD l

/-! Parts of a payment, and undoing a payment. -/

/-- How much of a payment goes to which due payment. -/
@[export pp_payment_parts]
def paymentPartsFfi (l : List DuePayment) (contractId : UInt64) (x : Int64) : List Part :=
  paymentParts contractId.toNat x.toInt l

@[export pp_parts_empty]
def partsEmpty (_ : Unit) : List Part := []

@[export pp_parts_push]
def partsPush (l : List Part) (dueId : UInt64) (cents : Int64) : List Part :=
  { dueId := dueId.toNat, cents := cents.toInt } :: l

@[export pp_parts_len]
def partsLen (l : List Part) : UInt64 := l.length.toUInt64

@[export pp_parts_due]
def partsDue (l : List Part) (i : UInt64) : UInt64 :=
  (l[i.toNat]?.map (·.dueId.toUInt64)).getD 0

@[export pp_parts_cents]
def partsCents (l : List Part) (i : UInt64) : Int64 :=
  (l[i.toNat]?.map (·.cents.toInt64)).getD 0

@[export pp_undo_ok]
def undoOk (parts : List Part) (l : List DuePayment) : UInt8 :=
  if (undoPayment parts l).isSome then 1 else 0

/-- The due payments after undoing; the list as it was if undoing is refused. -/
@[export pp_undo]
def undoFfi (parts : List Part) (l : List DuePayment) : List DuePayment :=
  (undoPayment parts l).getD l

/-! Recurring due payments. `monthly` is 1 for a step in months, 0 for a step
in days. -/

@[export pp_recurring_ok]
def recurringOk (l : List DuePayment) (contractId : UInt64) (amount : Int64)
    (monthly : UInt8) (y m d : Int64) (step count : UInt64) : UInt8 :=
  if (addRecurring contractId.toNat amount.toInt (monthly != 0)
    (Date.mk y.toInt m.toInt d.toInt) step.toNat count.toNat l).isSome then 1 else 0

/-- The list with the new due payments in front, the last one first; the list
as it was if the entry is refused. -/
@[export pp_recurring_add]
def recurringAdd (l : List DuePayment) (contractId : UInt64) (amount : Int64)
    (monthly : UInt8) (y m d : Int64) (step count : UInt64) : List DuePayment :=
  (addRecurring contractId.toNat amount.toInt (monthly != 0)
    (Date.mk y.toInt m.toInt d.toInt) step.toNat count.toNat l).getD l

/-! Calendar dates. -/

/-- 1 if the date exists in the calendar, 0 otherwise. -/
@[export pp_date_valid]
def dateValid (y m d : Int64) : UInt8 :=
  if (Date.mk y.toInt m.toInt d.toInt).Valid then 1 else 0

/-- The day number of a date. Only meaningful for a valid date. -/
@[export pp_date_to_day]
def dateToDay (y m d : Int64) : Int64 := (Date.mk y.toInt m.toInt d.toInt).toDay.toInt64

@[export pp_day_year]
def dayYear (n : Int64) : Int64 := (Date.ofDay n.toInt).year.toInt64

@[export pp_day_month]
def dayMonth (n : Int64) : Int64 := (Date.ofDay n.toInt).month.toInt64

@[export pp_day_day]
def dayDay (n : Int64) : Int64 := (Date.ofDay n.toInt).day.toInt64

end ProvedPayments.Ffi
