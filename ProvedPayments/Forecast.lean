import ProvedPayments.Model

/-!
# Forecast and outstanding amount

Definitions first, then one theorem per requirement in `REQUIREMENTS.md`.
-/

namespace ProvedPayments

/-- The due payments that fall on or before day `d`. -/
def dueBy (d : Day) (l : List DuePayment) : List DuePayment :=
  l.filter (fun p => p.dueDay ≤ d)

/-- The due payments that fall exactly on day `d`. -/
def dueOn (d : Day) (l : List DuePayment) : List DuePayment :=
  l.filter (fun p => p.dueDay = d)

/-- The total unpaid part of a list of due payments. -/
def totalRemaining (l : List DuePayment) : Cents := (l.map (·.remaining)).sum

/-- The amount that is due on or before day `d` and has not been paid. -/
def outstanding (dues : List DuePayment) (d : Day) : Cents :=
  totalRemaining (dueBy d dues)

/-- The balance expected at the end of day `d`, starting from the real balance
today and assuming every unpaid part is paid in full by its due day. Parts
that are already overdue are assumed to be paid as well. -/
def forecast (balance : Cents) (dues : List DuePayment) (d : Day) : Cents :=
  balance + outstanding dues d

/-! ## Helper lemmas -/

theorem totalRemaining_cons (p : DuePayment) (l : List DuePayment) :
    totalRemaining (p :: l) = p.remaining + totalRemaining l := by
  simp [totalRemaining]

theorem outstanding_cons (p : DuePayment) (l : List DuePayment) (d : Day) :
    outstanding (p :: l) d
      = outstanding l d + (if p.dueDay ≤ d then p.remaining else 0) := by
  simp only [outstanding, totalRemaining, dueBy, List.filter_cons]
  split <;> simp_all <;> omega

theorem totalRemaining_dueOn_cons (p : DuePayment) (l : List DuePayment) (d : Day) :
    totalRemaining (dueOn d (p :: l))
      = totalRemaining (dueOn d l) + (if p.dueDay = d then p.remaining else 0) := by
  simp only [totalRemaining, dueOn, List.filter_cons]
  split <;> simp_all <;> omega

/-! ## Requirements -/

/-- R1. With no due payments, the forecast is today's balance. -/
theorem forecast_nil (balance : Cents) (d : Day) :
    forecast balance [] d = balance := by
  simp [forecast, outstanding, totalRemaining, dueBy]

/-- R2. Adding one due payment changes the forecast by exactly its unpaid part
from its due day onwards, and not at all before. -/
theorem forecast_cons (balance : Cents) (p : DuePayment)
    (dues : List DuePayment) (d : Day) :
    forecast balance (p :: dues) d
      = forecast balance dues d + (if p.dueDay ≤ d then p.remaining else 0) := by
  simp only [forecast, outstanding_cons]; omega

/-- R3. Before the first due day, the forecast is today's balance. -/
theorem forecast_before_first (balance : Cents) (dues : List DuePayment)
    (d : Day) (h : ∀ p ∈ dues, d < p.dueDay) :
    forecast balance dues d = balance := by
  induction dues with
  | nil => exact forecast_nil balance d
  | cons p ps ih =>
    have hp : ¬ p.dueDay ≤ d := by
      have := h p (by simp); omega
    have hps : ∀ q ∈ ps, d < q.dueDay := fun q hq => h q (by simp [hq])
    rw [forecast_cons, ih hps]
    simp [hp]

/-- R4. From one day to the next, the forecast changes by exactly the unpaid
parts of the payments due on the new day. -/
theorem forecast_step (balance : Cents) (dues : List DuePayment) (d : Day) :
    forecast balance dues d
      = forecast balance dues (d - 1) + totalRemaining (dueOn d dues) := by
  induction dues with
  | nil => simp [forecast, outstanding, totalRemaining, dueBy, dueOn]
  | cons p ps ih =>
    rw [forecast_cons, forecast_cons, ih, totalRemaining_dueOn_cons]
    by_cases h1 : p.dueDay = d
    · have h2 : p.dueDay ≤ d := by omega
      have h3 : ¬ p.dueDay ≤ d - 1 := by omega
      rw [if_pos h2, if_neg h3, if_pos h1]; omega
    · by_cases h2 : p.dueDay ≤ d
      · have h3 : p.dueDay ≤ d - 1 := by omega
        rw [if_pos h2, if_pos h3, if_neg h1]; omega
      · have h3 : ¬ p.dueDay ≤ d - 1 := by omega
        rw [if_neg h2, if_neg h3, if_neg h1]; omega

/-- R5. The forecast does not depend on the order in which the due payments
are stored. -/
theorem forecast_perm (balance : Cents) {l₁ l₂ : List DuePayment}
    (h : l₁.Perm l₂) (d : Day) :
    forecast balance l₁ d = forecast balance l₂ d := by
  induction h with
  | nil => rfl
  | cons p _ ih => rw [forecast_cons, forecast_cons, ih]
  | swap p q l =>
    rw [forecast_cons, forecast_cons, forecast_cons, forecast_cons,
      Int.add_right_comm]
  | trans _ _ ih₁ ih₂ => rw [ih₁, ih₂]

/-- R6. If every due payment has been paid in full, the forecast is today's
balance on every day. -/
theorem forecast_all_paid (balance : Cents) (dues : List DuePayment) (d : Day)
    (h : ∀ p ∈ dues, p.paid = p.amount) :
    forecast balance dues d = balance := by
  induction dues with
  | nil => exact forecast_nil balance d
  | cons p ps ih =>
    have hp : p.remaining = 0 := by
      have := h p (by simp); simp only [DuePayment.remaining]; omega
    have hps : ∀ q ∈ ps, q.paid = q.amount := fun q hq => h q (by simp [hq])
    rw [forecast_cons, ih hps, hp]; simp

end ProvedPayments
