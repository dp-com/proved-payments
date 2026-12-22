import ProvedPayments.Forecast

/-!
# Recording an actual payment

A payment made under a contract is applied to that contract's due payments in
due-date order. What exceeds one due payment carries over to the next. What
cannot be applied to any due payment is returned as unallocated credit.
-/

namespace ProvedPayments

/-- How much of a payment `x` is applied to a due payment whose unpaid part is
`r`: as much as possible without exceeding `r`, and nothing if the payment
goes in the opposite direction. -/
def take (r x : Cents) : Cents :=
  if 0 ≤ r then (if 0 ≤ x then (if x ≤ r then x else r) else 0)
  else (if x ≤ 0 then (if r ≤ x then x else r) else 0)

/-- Apply payment `x` to the due payments of contract `c`, in list order.
Returns the updated list and the part of `x` that could not be applied. -/
def allocate (c : Nat) : Cents → List DuePayment → List DuePayment × Cents
  | x, [] => ([], x)
  | x, p :: ps =>
    if p.contractId = c then
      let t := take p.remaining x
      let r := allocate c (x - t) ps
      ({ p with paid := p.paid + t } :: r.1, r.2)
    else
      let r := allocate c x ps
      (p :: r.1, r.2)

/-- The due payments ordered by due day, earliest first. -/
def sortByDue (l : List DuePayment) : List DuePayment :=
  l.mergeSort (fun a b => decide (a.dueDay ≤ b.dueDay))

/-- Record an actual payment of `x` under contract `c`. Returns the updated
due payments, ordered by due day, and the unallocated credit. -/
def recordPayment (c : Nat) (x : Cents) (dues : List DuePayment) :
    List DuePayment × Cents :=
  allocate c x (sortByDue dues)

/-- The total paid so far over a list of due payments. -/
def totalPaid (l : List DuePayment) : Cents := (l.map (·.paid)).sum

/-- An unpaid part `r` and an amount `x` point the same way: both money in,
or both money out. -/
def SameDirection (r x : Cents) : Prop := (0 < r ∧ 0 < x) ∨ (r < 0 ∧ x < 0)

/-- A due payment is not overpaid, and not paid in the wrong direction. -/
def WithinDue (p : DuePayment) : Prop :=
  (0 ≤ p.amount → 0 ≤ p.paid ∧ p.paid ≤ p.amount) ∧
  (p.amount ≤ 0 → p.amount ≤ p.paid ∧ p.paid ≤ 0)

/-! ## Helper lemmas -/

theorem allocate_cons_same {c : Nat} {p : DuePayment} (h : p.contractId = c)
    (x : Cents) (ps : List DuePayment) :
    allocate c x (p :: ps)
      = ({ p with paid := p.paid + take p.remaining x }
            :: (allocate c (x - take p.remaining x) ps).1,
          (allocate c (x - take p.remaining x) ps).2) := by
  simp [allocate, h]

theorem allocate_cons_other {c : Nat} {p : DuePayment} (h : p.contractId ≠ c)
    (x : Cents) (ps : List DuePayment) :
    allocate c x (p :: ps) = (p :: (allocate c x ps).1, (allocate c x ps).2) := by
  simp [allocate, h]

theorem take_zero (r : Cents) : take r 0 = 0 := by
  unfold take; repeat' split
  all_goals omega

theorem totalPaid_cons (p : DuePayment) (l : List DuePayment) :
    totalPaid (p :: l) = p.paid + totalPaid l := by
  simp [totalPaid]

theorem allocate_zero (c : Nat) (l : List DuePayment) : allocate c 0 l = (l, 0) := by
  induction l with
  | nil => rfl
  | cons p ps ih =>
    by_cases h : p.contractId = c
    · rw [allocate_cons_same h, take_zero]; simp [ih]
    · rw [allocate_cons_other h]; simp [ih]

theorem allocate_totalPaid (c : Nat) (x : Cents) (l : List DuePayment) :
    totalPaid (allocate c x l).1 + (allocate c x l).2 = totalPaid l + x := by
  induction l generalizing x with
  | nil => simp [allocate, totalPaid]
  | cons p ps ih =>
    by_cases h : p.contractId = c
    · rw [allocate_cons_same h]
      have := ih (x - take p.remaining x)
      simp only [totalPaid_cons] at this ⊢; omega
    · rw [allocate_cons_other h]
      have := ih x
      simp only [totalPaid_cons] at this ⊢; omega

theorem allocate_totalRemaining (c : Nat) (x : Cents) (l : List DuePayment) :
    totalRemaining (allocate c x l).1 + x = totalRemaining l + (allocate c x l).2 := by
  induction l generalizing x with
  | nil => simp [allocate, totalRemaining]
  | cons p ps ih =>
    by_cases h : p.contractId = c
    · rw [allocate_cons_same h]
      have := ih (x - take p.remaining x)
      simp only [totalRemaining_cons, DuePayment.remaining] at this ⊢; omega
    · rw [allocate_cons_other h]
      have := ih x
      simp only [totalRemaining_cons] at this ⊢; omega

/-- The unallocated credit lies between zero and the payment. -/
theorem allocate_leftover_between (c : Nat) (x : Cents) (l : List DuePayment) :
    (0 ≤ x → 0 ≤ (allocate c x l).2 ∧ (allocate c x l).2 ≤ x) ∧
    (x ≤ 0 → x ≤ (allocate c x l).2 ∧ (allocate c x l).2 ≤ 0) := by
  induction l generalizing x with
  | nil => simp [allocate]
  | cons p ps ih =>
    by_cases h : p.contractId = c
    · rw [allocate_cons_same h]
      have := ih (x - take p.remaining x)
      revert this
      generalize (allocate c (x - take p.remaining x) ps).2 = e
      generalize p.remaining = r
      unfold take; repeat' split
      all_goals (intro ⟨h1, h2⟩; constructor <;> intro h3 <;> omega)
    · rw [allocate_cons_other h]; exact ih x

theorem allocate_mem_other (c : Nat) (x : Cents) (l : List DuePayment)
    (q : DuePayment) (hq : q.contractId ≠ c) :
    q ∈ (allocate c x l).1 ↔ q ∈ l := by
  induction l generalizing x with
  | nil => simp [allocate]
  | cons p ps ih =>
    by_cases h : p.contractId = c
    · rw [allocate_cons_same h]
      have h1 : q ≠ { p with paid := p.paid + take p.remaining x } := by
        intro e; apply hq; rw [e]; exact h
      have h2 : q ≠ p := by intro e; apply hq; rw [e]; exact h
      simp [h1, h2, ih]
    · rw [allocate_cons_other h]; simp [ih]

theorem allocate_withinDue (c : Nat) (x : Cents) (l : List DuePayment)
    (hl : ∀ p ∈ l, WithinDue p) : ∀ p ∈ (allocate c x l).1, WithinDue p := by
  induction l generalizing x with
  | nil => simp [allocate]
  | cons p ps ih =>
    have hp : WithinDue p := hl p (by simp)
    have hps : ∀ q ∈ ps, WithinDue q := fun q hq => hl q (by simp [hq])
    by_cases h : p.contractId = c
    · rw [allocate_cons_same h]
      intro q hq
      rcases List.mem_cons.mp hq with rfl | hq
      · revert hp
        simp only [WithinDue, DuePayment.remaining]
        generalize p.amount = a
        generalize p.paid = b
        unfold take; repeat' split
        all_goals (intro ⟨h1, h2⟩; constructor <;> intro h3 <;> omega)
      · exact ih _ hps q hq
    · rw [allocate_cons_other h]
      intro q hq
      rcases List.mem_cons.mp hq with rfl | hq
      · exact hp
      · exact ih _ hps q hq

theorem allocate_leftover_settled (c : Nat) (x : Cents) (l : List DuePayment) :
    ∀ q ∈ (allocate c x l).1, q.contractId = c →
      ¬ SameDirection q.remaining (allocate c x l).2 := by
  induction l generalizing x with
  | nil => simp [allocate]
  | cons p ps ih =>
    by_cases h : p.contractId = c
    · rw [allocate_cons_same h]
      intro q hq hc
      rcases List.mem_cons.mp hq with rfl | hq
      · have hb := allocate_leftover_between c (x - take p.remaining x) ps
        revert hb
        simp only [SameDirection, DuePayment.remaining]
        generalize (allocate c (x - take (p.amount - p.paid) x) ps).2 = e
        generalize p.amount = a
        generalize p.paid = b
        unfold take; repeat' split
        all_goals (intro ⟨h1, h2⟩; omega)
      · exact ih _ q hq hc
    · rw [allocate_cons_other h]
      intro q hq hc
      rcases List.mem_cons.mp hq with rfl | hq
      · exact absurd hc h
      · exact ih _ q hq hc

/-- In list order: if a later due payment received money, no earlier due
payment of the contract is still owed in the direction of the payment. -/
theorem allocate_earliest_first (c : Nat) (x : Cents) (l : List DuePayment)
    (i j : Nat) (hij : i < j) (qi qj pj : DuePayment)
    (hi : (allocate c x l).1[i]? = some qi)
    (hj : (allocate c x l).1[j]? = some qj)
    (hjo : l[j]? = some pj)
    (hc : qi.contractId = c)
    (htouched : qj.paid ≠ pj.paid) :
    ¬ SameDirection qi.remaining x := by
  induction l generalizing x i j with
  | nil => simp at hjo
  | cons p ps ih =>
    obtain ⟨j, rfl⟩ : ∃ j', j = j' + 1 := ⟨j - 1, by omega⟩
    simp only [List.getElem?_cons_succ] at hjo
    by_cases h : p.contractId = c
    · rw [allocate_cons_same h] at hi hj
      simp only [List.getElem?_cons_succ] at hj
      have hne : x - take p.remaining x ≠ 0 := by
        intro h0
        rw [h0, allocate_zero] at hj
        simp only at hj
        rw [hjo] at hj
        exact htouched (by cases hj; rfl)
      cases i with
      | zero =>
        simp only [List.getElem?_cons_zero, Option.some.injEq] at hi
        subst hi
        revert hne
        simp only [SameDirection, DuePayment.remaining]
        generalize p.amount = a
        generalize p.paid = b
        unfold take; repeat' split
        all_goals (intro h1; omega)
      | succ i =>
        simp only [List.getElem?_cons_succ] at hi
        have := ih (x - take p.remaining x) i j (by omega) hi hj hjo
        revert this hne
        simp only [SameDirection]
        generalize qi.remaining = s
        generalize p.remaining = r
        unfold take; repeat' split
        all_goals (intro h1 h2; omega)
    · rw [allocate_cons_other h] at hi hj
      simp only [List.getElem?_cons_succ] at hj
      cases i with
      | zero =>
        simp only [List.getElem?_cons_zero, Option.some.injEq] at hi
        subst hi
        exact absurd hc h
      | succ i =>
        simp only [List.getElem?_cons_succ] at hi
        exact ih x i j (by omega) hi hj hjo

theorem perm_sum_map (f : DuePayment → Cents) {l₁ l₂ : List DuePayment}
    (h : l₁.Perm l₂) : (l₁.map f).sum = (l₂.map f).sum := by
  induction h with
  | nil => rfl
  | cons p _ ih => simp [ih]
  | swap p q l => simp only [List.map_cons, List.sum_cons]; omega
  | trans _ _ ih₁ ih₂ => rw [ih₁, ih₂]

theorem sortByDue_perm (l : List DuePayment) : (sortByDue l).Perm l :=
  List.mergeSort_perm l _

/-! ## Requirements -/

/-- R7. Recording a payment loses no money: what is added to the due payments
plus the unallocated credit equals the payment. -/
theorem recordPayment_conserves (c : Nat) (x : Cents) (dues : List DuePayment) :
    totalPaid (recordPayment c x dues).1 + (recordPayment c x dues).2
      = totalPaid dues + x := by
  unfold recordPayment
  rw [allocate_totalPaid]
  simp only [totalPaid]
  rw [perm_sum_map _ (sortByDue_perm dues)]

/-- R8. Recording a payment under one contract leaves the due payments of
every other contract exactly as they were. -/
theorem recordPayment_other_contracts (c : Nat) (x : Cents)
    (dues : List DuePayment) (q : DuePayment) (hq : q.contractId ≠ c) :
    q ∈ (recordPayment c x dues).1 ↔ q ∈ dues := by
  unfold recordPayment
  rw [allocate_mem_other c x _ q hq]
  exact (sortByDue_perm dues).mem_iff

/-- R9. Recording a payment never overpays a due payment and never pays one
in the wrong direction. -/
theorem recordPayment_never_overpays (c : Nat) (x : Cents)
    (dues : List DuePayment) (h : ∀ p ∈ dues, WithinDue p) :
    ∀ p ∈ (recordPayment c x dues).1, WithinDue p := by
  unfold recordPayment
  apply allocate_withinDue
  intro p hp
  exact h p ((sortByDue_perm dues).mem_iff.mp hp)

/-- R10a. Payments are applied in due-date order: the list a payment is
applied to is ordered by due day, earliest first. -/
theorem sortByDue_sorted (dues : List DuePayment) :
    (sortByDue dues).Pairwise (fun a b => a.dueDay ≤ b.dueDay) := by
  have := List.pairwise_mergeSort
    (le := fun (a b : DuePayment) => decide (a.dueDay ≤ b.dueDay))
    (by intro a b c; simp only [decide_eq_true_eq]; omega)
    (by intro a b; simp only [Bool.or_eq_true, decide_eq_true_eq]; omega)
    dues
  simpa [sortByDue] using this

/-- R10b. Excess carries over only once earlier due payments are covered: if a
later due payment received money, no earlier due payment of the same contract
is still owed in the direction of the payment. Positions `i < j` refer to the
due-date order. -/
theorem recordPayment_earliest_first (c : Nat) (x : Cents)
    (dues : List DuePayment) (i j : Nat) (hij : i < j)
    (qi qj pj : DuePayment)
    (hi : (recordPayment c x dues).1[i]? = some qi)
    (hj : (recordPayment c x dues).1[j]? = some qj)
    (hjo : (sortByDue dues)[j]? = some pj)
    (hc : qi.contractId = c)
    (htouched : qj.paid ≠ pj.paid) :
    ¬ SameDirection qi.remaining x :=
  allocate_earliest_first c x (sortByDue dues) i j hij qi qj pj hi hj hjo hc htouched

/-- R11. Unallocated credit only remains when the contract has nothing left to
pay in that direction. -/
theorem recordPayment_credit_only_when_settled (c : Nat) (x : Cents)
    (dues : List DuePayment) :
    ∀ q ∈ (recordPayment c x dues).1, q.contractId = c →
      ¬ SameDirection q.remaining (recordPayment c x dues).2 :=
  allocate_leftover_settled c x (sortByDue dues)

/-- R12. Recording a payment does not change where the account ends up: the
new balance plus everything still unpaid equals the old balance plus everything
that was unpaid, apart from the unallocated credit. -/
theorem recordPayment_keeps_final_forecast (balance : Cents) (c : Nat)
    (x : Cents) (dues : List DuePayment) :
    (balance + x) + totalRemaining (recordPayment c x dues).1
      = balance + totalRemaining dues + (recordPayment c x dues).2 := by
  unfold recordPayment
  have h1 := allocate_totalRemaining c x (sortByDue dues)
  have h2 : totalRemaining (sortByDue dues) = totalRemaining dues :=
    perm_sum_map _ (sortByDue_perm dues)
  omega

end ProvedPayments
