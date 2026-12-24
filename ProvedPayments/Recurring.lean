import ProvedPayments.Date
import ProvedPayments.Store

/-!
# Recurring due payments

Entering many due payments at once: the same amount for the same contract,
repeated every so many days or every so many months.

A monthly schedule keeps the day of the month of the first date. In a month
that is too short for it, the payment falls on the last day of that month;
the following months go back to the original day.
-/

namespace ProvedPayments

/-- The date `n` months after `start`: same day of the month, or the last day
of the month if the month is shorter. -/
def addMonths (start : Date) (n : Nat) : Date :=
  let t := start.year * 12 + (start.month - 1) + n
  let y := t / 12
  let m := t % 12 + 1
  ⟨y, m, if start.day ≤ daysInMonth y m then start.day else daysInMonth y m⟩

/-- Day numbers of `count` dates, `step` months apart, beginning at `start`. -/
def monthlyDays (start : Date) (step count : Nat) : List Day :=
  (List.range count).map (fun k => (addMonths start (step * k)).toDay)

/-- `count` day numbers, `step` days apart, beginning at `start`. -/
def everyDays (start : Day) (step count : Nat) : List Day :=
  (List.range count).map (fun k => start + ((step * k : Nat) : Int))

/-- Add one unpaid due payment per day in the list, in the order of the list. -/
def addDues (c : Nat) (amount : Cents) : List Day → List DuePayment → List DuePayment
  | [], dues => dues
  | d :: ds, dues => addDues c amount ds (addDue c amount d dues)

/-- What is asked of a recurring entry: a first date that exists, a step of
at least one, and at least one payment. -/
def RecurringOk (start : Date) (step count : Nat) : Prop :=
  start.Valid ∧ 1 ≤ step ∧ 1 ≤ count

instance (start : Date) (step count : Nat) : Decidable (RecurringOk start step count) :=
  inferInstanceAs (Decidable (_ ∧ _ ∧ _))

/-- The days of a recurring entry: every `step` months, or every `step` days. -/
def recurringDays (monthly : Bool) (start : Date) (step count : Nat) : List Day :=
  if monthly then monthlyDays start step count else everyDays start.toDay step count

/-- Add a recurring entry, or refuse it if it is not well formed. -/
def addRecurring (c : Nat) (amount : Cents) (monthly : Bool) (start : Date)
    (step count : Nat) (dues : List DuePayment) : Option (List DuePayment) :=
  if RecurringOk start step count then
    some (addDues c amount (recurringDays monthly start step count) dues)
  else none

/-! ## Helper lemmas -/

theorem daysInMonth_ge (y m : Int) : 28 ≤ daysInMonth y m := by
  unfold daysInMonth
  split
  · split <;> omega
  · split <;> omega

theorem addMonths_valid (start : Date) (h : start.Valid) (n : Nat) :
    (addMonths start n).Valid := by
  have hd := daysInMonth_ge ((start.year * 12 + (start.month - 1) + n) / 12)
    ((start.year * 12 + (start.month - 1) + n) % 12 + 1)
  obtain ⟨_, _, h3, _⟩ := h
  simp only [addMonths, Date.Valid]
  refine ⟨by omega, by omega, ?_, ?_⟩
  · split <;> omega
  · split <;> omega

theorem addMonths_before (start : Date) (h : start.Valid) (a b : Nat) (hab : a < b) :
    (addMonths start a).Before (addMonths start b) := by
  obtain ⟨h1, h2, _, _⟩ := h
  simp only [addMonths, Date.Before]
  omega

/-! ## Requirements -/

/-- R32. The date `n` months after a valid date exists, lies exactly `n`
months later in the calendar, and has the same day of the month, or the last
day of its month if that month is shorter. Zero months later is the date
itself. -/
theorem addMonths_spec (start : Date) (h : start.Valid) (n : Nat) :
    (addMonths start n).Valid ∧
    (addMonths start n).year * 12 + (addMonths start n).month
      = start.year * 12 + start.month + n ∧
    (addMonths start n).day
      = (if start.day ≤ daysInMonth (addMonths start n).year (addMonths start n).month
          then start.day
          else daysInMonth (addMonths start n).year (addMonths start n).month) ∧
    addMonths start 0 = start := by
  refine ⟨addMonths_valid start h n, ?_, rfl, ?_⟩
  · simp only [addMonths]; omega
  · obtain ⟨h1, h2, _, h4⟩ := h
    have hy : (start.year * 12 + (start.month - 1) + ((0 : Nat) : Int)) / 12 = start.year := by
      omega
    have hm : (start.year * 12 + (start.month - 1) + ((0 : Nat) : Int)) % 12 + 1
        = start.month := by omega
    simp only [addMonths, hy, hm, if_pos h4]

/-- R33. A monthly schedule has exactly the number of payments asked for; the
payment numbered `k` (counting from 0) falls `step * k` months after the
first date; and each payment is on a later day than the one before. -/
theorem monthlyDays_spec (start : Date) (h : start.Valid) (step count : Nat)
    (hs : 1 ≤ step) :
    (monthlyDays start step count).length = count ∧
    (∀ k, k < count →
      (monthlyDays start step count)[k]? = some (addMonths start (step * k)).toDay) ∧
    (∀ j k, j < k → k < count →
      (addMonths start (step * j)).toDay < (addMonths start (step * k)).toDay) := by
  refine ⟨by simp [monthlyDays], ?_, ?_⟩
  · intro k hk
    simp [monthlyDays, hk]
  · intro j k hjk _
    have hlt : step * j < step * k := Nat.mul_lt_mul_of_pos_left hjk hs
    exact toDay_lt_of_before _ _ (addMonths_valid start h _) (addMonths_valid start h _)
      (addMonths_before start h _ _ hlt)

/-- R34. A schedule in days has exactly the number of payments asked for, and
the payment numbered `k` (counting from 0) falls `step * k` days after the
first day. -/
theorem everyDays_spec (start : Day) (step count : Nat) :
    (everyDays start step count).length = count ∧
    ∀ k, k < count →
      (everyDays start step count)[k]? = some (start + ((step * k : Nat) : Int)) := by
  refine ⟨by simp [everyDays], ?_⟩
  intro k hk
  simp [everyDays, hk]

/-- R35. Adding due payments for a list of days keeps consistent data
consistent, leaves the existing due payments exactly as they were, and adds
exactly one unpaid due payment per day, each for the given contract and
amount. -/
theorem addDues_spec (c : Nat) (amount : Cents) (days : List Day)
    (dues : List DuePayment) (h : Consistent dues) :
    Consistent (addDues c amount days dues) ∧
    ∃ added, addDues c amount days dues = added ++ dues ∧
      added.map (fun p => (p.contractId, p.amount, p.dueDay, p.paid))
        = days.reverse.map (fun d => (c, amount, d, (0 : Int))) := by
  induction days generalizing dues with
  | nil => exact ⟨h, [], rfl, rfl⟩
  | cons d ds ih =>
    obtain ⟨hc, added, heq, hmap⟩ := ih (addDue c amount d dues)
      (addDue_consistent c amount d dues h).1
    refine ⟨hc, added ++ [(⟨nextId dues, c, amount, d, 0⟩ : DuePayment)], ?_, ?_⟩
    · simp only [addDues, List.append_assoc, List.singleton_append]
      exact heq
    · simp [hmap]

/-- R36. Adding due payments for a list of days changes the forecast for a
day by the amount, once for each of the listed days that is on or before it. -/
theorem addDues_forecast (balance : Cents) (c : Nat) (amount : Cents)
    (days : List Day) (dues : List DuePayment) (d : Day) :
    forecast balance (addDues c amount days dues) d
      = forecast balance dues d
        + amount * ((days.filter (fun x => x ≤ d)).length : Int) := by
  induction days generalizing dues with
  | nil => simp [addDues]
  | cons x xs ih =>
    simp only [addDues]
    rw [ih, addDue_forecast]
    by_cases hx : x ≤ d
    · simp only [List.filter_cons, hx, decide_true, if_true, List.length_cons]
      rw [Int.natCast_succ, Int.mul_add]
      omega
    · simp only [List.filter_cons, hx, decide_false, Bool.false_eq_true, if_false]
      omega

/-- R37. A recurring entry is accepted exactly when its first date exists,
its interval is at least one and it has at least one payment; an accepted
entry adds the due payments for its days and nothing else. -/
theorem addRecurring_spec (c : Nat) (amount : Cents) (monthly : Bool) (start : Date)
    (step count : Nat) (dues : List DuePayment) :
    ((addRecurring c amount monthly start step count dues).isSome
      ↔ RecurringOk start step count) ∧
    ∀ result, addRecurring c amount monthly start step count dues = some result →
      result = addDues c amount (recurringDays monthly start step count) dues := by
  unfold addRecurring
  split <;> simp_all

end ProvedPayments
