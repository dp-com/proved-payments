import ProvedPayments.Payment

/-!
# Stored data

What must hold of the due payments kept in the database, a check for it, and
proofs that the operations of the core keep it true. The shell runs the check
on everything it reads, so data that was edited by hand or damaged is refused
instead of being used.
-/

namespace ProvedPayments

/-- Stored due payments are consistent when no two share an id and none is
overpaid or paid in the wrong direction. -/
def Consistent (dues : List DuePayment) : Prop :=
  (dues.map (·.id)).Nodup ∧ ∀ p ∈ dues, WithinDue p

instance (p : DuePayment) : Decidable (WithinDue p) :=
  inferInstanceAs (Decidable (_ ∧ _))

instance (dues : List DuePayment) : Decidable (Consistent dues) :=
  inferInstanceAs (Decidable (_ ∧ _))

/-- The check the shell runs on data read from the database. -/
def checkDues (dues : List DuePayment) : Bool := decide (Consistent dues)

/-- What a contract fixed about a due payment: everything except how much has
been paid. -/
def DuePayment.terms (p : DuePayment) : Nat × Nat × Cents × Day :=
  (p.id, p.contractId, p.amount, p.dueDay)

/-- An id larger than every id in use. -/
def nextId : List DuePayment → Nat
  | [] => 1
  | p :: ps => max (p.id + 1) (nextId ps)

/-- Add an unpaid due payment under a fresh id. -/
def addDue (c : Nat) (amount : Cents) (dueDay : Day) (dues : List DuePayment) :
    List DuePayment :=
  { id := nextId dues, contractId := c, amount := amount, dueDay := dueDay, paid := 0 }
    :: dues

/-! ## Helper lemmas -/

theorem allocate_map {α : Type} (f : DuePayment → α)
    (hf : ∀ (p : DuePayment) (b : Cents), f { p with paid := b } = f p)
    (c : Nat) (x : Cents) (l : List DuePayment) :
    (allocate c x l).1.map f = l.map f := by
  induction l generalizing x with
  | nil => simp [allocate]
  | cons p ps ih =>
    by_cases h : p.contractId = c
    · rw [allocate_cons_same h]; simp [hf, ih]
    · rw [allocate_cons_other h]; simp [ih]

theorem recordPayment_map_perm {α : Type} (f : DuePayment → α)
    (hf : ∀ (p : DuePayment) (b : Cents), f { p with paid := b } = f p)
    (c : Nat) (x : Cents) (dues : List DuePayment) :
    ((recordPayment c x dues).1.map f).Perm (dues.map f) := by
  unfold recordPayment
  rw [allocate_map f hf]
  exact (sortByDue_perm dues).map f

theorem id_lt_nextId (dues : List DuePayment) : ∀ p ∈ dues, p.id < nextId dues := by
  induction dues with
  | nil => simp
  | cons q qs ih =>
    intro p hp
    simp only [nextId]
    rcases List.mem_cons.mp hp with rfl | hp
    · omega
    · have := ih p hp; omega

/-! ## Requirements -/

/-- R18. The check accepts exactly the consistent data. -/
theorem checkDues_iff (dues : List DuePayment) :
    checkDues dues = true ↔ Consistent dues := by
  simp [checkDues]

/-- R19. Recording a payment keeps consistent data consistent. -/
theorem recordPayment_consistent (c : Nat) (x : Cents) (dues : List DuePayment)
    (h : Consistent dues) : Consistent (recordPayment c x dues).1 := by
  constructor
  · exact (recordPayment_map_perm (·.id) (fun _ _ => rfl) c x dues).nodup_iff.mpr h.1
  · exact recordPayment_never_overpays c x dues h.2

/-- R20. Recording a payment adds no due payment, removes none, and changes
nothing about any of them except the amount paid. -/
theorem recordPayment_keeps_terms (c : Nat) (x : Cents) (dues : List DuePayment) :
    ((recordPayment c x dues).1.map DuePayment.terms).Perm
      (dues.map DuePayment.terms) :=
  recordPayment_map_perm _ (fun _ _ => rfl) c x dues

/-- R21. Adding a due payment keeps consistent data consistent, and leaves the
existing due payments exactly as they were. -/
theorem addDue_consistent (c : Nat) (amount : Cents) (dueDay : Day)
    (dues : List DuePayment) (h : Consistent dues) :
    Consistent (addDue c amount dueDay dues) ∧
    (addDue c amount dueDay dues).tail = dues := by
  refine ⟨⟨?_, ?_⟩, rfl⟩
  · simp only [addDue, List.map_cons, List.nodup_cons]
    refine ⟨?_, h.1⟩
    intro hmem
    obtain ⟨p, hp, hid⟩ := List.mem_map.mp hmem
    have := id_lt_nextId dues p hp
    omega
  · intro p hp
    rcases List.mem_cons.mp hp with rfl | hp
    · simp only [WithinDue]; omega
    · exact h.2 p hp

/-- R22. A new due payment is unpaid, and changes the forecast by exactly its
amount from its due day onwards. -/
theorem addDue_forecast (balance : Cents) (c : Nat) (amount : Cents)
    (dueDay : Day) (dues : List DuePayment) (d : Day) :
    forecast balance (addDue c amount dueDay dues) d
      = forecast balance dues d + (if dueDay ≤ d then amount else 0) := by
  unfold addDue
  rw [forecast_cons]
  simp [DuePayment.remaining]

end ProvedPayments
