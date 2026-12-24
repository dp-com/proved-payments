import ProvedPayments.Change

/-!
# Undoing an actual payment

When a payment is recorded, the core also reports its **parts**: how much of
it went to which due payment. The shell stores the parts with the payment.
Undoing the payment takes each part back off its due payment.
-/

namespace ProvedPayments

/-- The part of an actual payment that was applied to one due payment. -/
structure Part where
  dueId : Nat
  cents : Cents
  deriving Repr, DecidableEq

/-- The parts of a payment `x` applied to contract `c`'s due payments in list
order. Follows `allocate` step by step; due payments that receive nothing are
left out. -/
def allocateParts (c : Nat) : Cents → List DuePayment → List Part
  | _, [] => []
  | x, p :: ps =>
    if p.contractId = c then
      if take p.remaining x = 0 then allocateParts c (x - take p.remaining x) ps
      else ⟨p.id, take p.remaining x⟩ :: allocateParts c (x - take p.remaining x) ps
    else allocateParts c x ps

/-- The parts of recording a payment of `x` under contract `c`. -/
def paymentParts (c : Nat) (x : Cents) (dues : List DuePayment) : List Part :=
  allocateParts c x (sortByDue dues)

/-- The total of a list of parts. -/
def totalParts (parts : List Part) : Cents := (parts.map (·.cents)).sum

/-- Add `t` to what has been paid on the due payment with the given id. -/
def addPaid (id : Nat) (t : Cents) (dues : List DuePayment) : List DuePayment :=
  dues.map (fun p => if p.id = id then { p with paid := p.paid + t } else p)

/-- Add every part to its due payment. -/
def applyParts : List Part → List DuePayment → List DuePayment
  | [], dues => dues
  | pt :: pts, dues => applyParts pts (addPaid pt.dueId pt.cents dues)

/-- The same parts with opposite sign. -/
def reverseParts (parts : List Part) : List Part :=
  parts.map (fun pt => ⟨pt.dueId, -pt.cents⟩)

/-- Take every part back off its due payment. -/
def undoParts (parts : List Part) (dues : List DuePayment) : List DuePayment :=
  applyParts (reverseParts parts) dues

/-- Undo a payment with the given parts. Refused (`none`) if a due payment it
was applied to no longer exists, or if taking the parts back would leave the
data inconsistent. -/
def undoPayment (parts : List Part) (dues : List DuePayment) :
    Option (List DuePayment) :=
  if (∀ pt ∈ parts, pt.dueId ∈ dues.map (·.id)) ∧ Consistent (undoParts parts dues) then
    some (undoParts parts dues)
  else none

/-! ## Helper lemmas -/

theorem allocateParts_cons_same {c : Nat} {p : DuePayment} (h : p.contractId = c)
    (x : Cents) (ps : List DuePayment) :
    allocateParts c x (p :: ps)
      = if take p.remaining x = 0 then allocateParts c (x - take p.remaining x) ps
        else ⟨p.id, take p.remaining x⟩ :: allocateParts c (x - take p.remaining x) ps := by
  simp [allocateParts, h]

theorem allocateParts_cons_other {c : Nat} {p : DuePayment} (h : p.contractId ≠ c)
    (x : Cents) (ps : List DuePayment) :
    allocateParts c x (p :: ps) = allocateParts c x ps := by
  simp [allocateParts, h]

theorem addPaid_map {α : Type} (f : DuePayment → α)
    (hf : ∀ (p : DuePayment) (b : Cents), f { p with paid := b } = f p)
    (id : Nat) (t : Cents) (l : List DuePayment) :
    (addPaid id t l).map f = l.map f := by
  simp only [addPaid, List.map_map]
  apply List.map_congr_left
  intro p _
  simp only [Function.comp]
  split
  · exact hf p _
  · rfl

theorem applyParts_map {α : Type} (f : DuePayment → α)
    (hf : ∀ (p : DuePayment) (b : Cents), f { p with paid := b } = f p)
    (parts : List Part) (l : List DuePayment) :
    (applyParts parts l).map f = l.map f := by
  induction parts generalizing l with
  | nil => rfl
  | cons pt pts ih => simp only [applyParts]; rw [ih, addPaid_map f hf]

theorem addPaid_none {id : Nat} (t : Cents) {l : List DuePayment}
    (h : ∀ r ∈ l, r.id ≠ id) : addPaid id t l = l := by
  induction l with
  | nil => rfl
  | cons r rs ih =>
    have h1 : r.id ≠ id := h r (by simp)
    have h2 := ih (fun r hr => h r (by simp [hr]))
    simp only [addPaid, List.map_cons, h1, if_false] at h2 ⊢
    rw [h2]

theorem addPaid_cons_ne {id : Nat} (t : Cents) {q : DuePayment} (l : List DuePayment)
    (h : q.id ≠ id) : addPaid id t (q :: l) = q :: addPaid id t l := by
  simp [addPaid, h]

theorem addPaid_cons_eq (t : Cents) (q : DuePayment) {l : List DuePayment}
    (h : ∀ r ∈ l, r.id ≠ q.id) :
    addPaid q.id t (q :: l) = { q with paid := q.paid + t } :: l := by
  have := addPaid_none t h
  simp only [addPaid] at this
  simp [addPaid, this]

theorem applyParts_cons_skip (parts : List Part) (q : DuePayment) (l : List DuePayment)
    (h : ∀ pt ∈ parts, pt.dueId ≠ q.id) :
    applyParts parts (q :: l) = q :: applyParts parts l := by
  induction parts generalizing l with
  | nil => rfl
  | cons pt pts ih =>
    have h1 : q.id ≠ pt.dueId := fun e => h pt (by simp) e.symm
    simp only [applyParts]
    rw [addPaid_cons_ne _ _ h1, ih _ (fun pt' hp => h pt' (by simp [hp]))]

theorem allocateParts_ids (c : Nat) (x : Cents) (l : List DuePayment) :
    ∀ pt ∈ allocateParts c x l, pt.dueId ∈ l.map (·.id) := by
  induction l generalizing x with
  | nil => simp [allocateParts]
  | cons p ps ih =>
    intro pt hpt
    by_cases h : p.contractId = c
    · rw [allocateParts_cons_same h] at hpt
      split at hpt
      · simp [ih _ pt hpt]
      · rcases List.mem_cons.mp hpt with rfl | hpt
        · simp
        · simp [ih _ pt hpt]
    · rw [allocateParts_cons_other h] at hpt
      simp [ih _ pt hpt]

theorem reverseParts_ids (parts : List Part) :
    ∀ pt ∈ reverseParts parts, ∃ pt' ∈ parts, pt.dueId = pt'.dueId := by
  intro pt hpt
  obtain ⟨pt', h, rfl⟩ := List.mem_map.mp hpt
  exact ⟨pt', h, rfl⟩

/-- The parts describe what `allocate` did. -/
theorem applyParts_allocate (c : Nat) (x : Cents) (l : List DuePayment)
    (hn : (l.map (·.id)).Nodup) :
    applyParts (allocateParts c x l) l = (allocate c x l).1 := by
  induction l generalizing x with
  | nil => simp [allocateParts, allocate, applyParts]
  | cons p ps ih =>
    simp only [List.map_cons, List.nodup_cons] at hn
    have hskip : ∀ y, ∀ pt ∈ allocateParts c y ps, pt.dueId ≠ p.id := by
      intro y pt hpt e
      exact hn.1 (e ▸ allocateParts_ids c y ps pt hpt)
    by_cases h : p.contractId = c
    · rw [allocateParts_cons_same h, allocate_cons_same h]
      split
      · rename_i h0
        rw [applyParts_cons_skip _ _ _ (hskip _), ih _ hn.2, h0]
        simp
      · simp only [applyParts]
        rw [addPaid_cons_eq _ _ (no_other_with_id hn.1)]
        rw [applyParts_cons_skip _ { p with paid := p.paid + take p.remaining x } _
          (fun pt hpt => hskip _ pt hpt), ih _ hn.2]
    · rw [allocateParts_cons_other h, allocate_cons_other h]
      rw [applyParts_cons_skip _ _ _ (hskip _), ih _ hn.2]

/-- Taking the parts back restores the list `allocate` started from. -/
theorem undoParts_allocate (c : Nat) (x : Cents) (l : List DuePayment)
    (hn : (l.map (·.id)).Nodup) :
    undoParts (allocateParts c x l) (allocate c x l).1 = l := by
  induction l generalizing x with
  | nil => simp [allocateParts, allocate, undoParts, reverseParts, applyParts]
  | cons p ps ih =>
    simp only [List.map_cons, List.nodup_cons] at hn
    have hskip : ∀ y, ∀ pt ∈ reverseParts (allocateParts c y ps), pt.dueId ≠ p.id := by
      intro y pt hpt e
      obtain ⟨pt', h', e'⟩ := reverseParts_ids _ pt hpt
      exact hn.1 (e ▸ e' ▸ allocateParts_ids c y ps pt' h')
    by_cases h : p.contractId = c
    · rw [allocateParts_cons_same h, allocate_cons_same h]
      split
      · rename_i h0
        have := ih (x - take p.remaining x) hn.2
        simp only [undoParts] at this ⊢
        rw [applyParts_cons_skip _ { p with paid := p.paid + take p.remaining x } _
          (fun pt hpt => hskip _ pt hpt), this, h0]
        simp
      · have := ih (x - take p.remaining x) hn.2
        simp only [undoParts] at this ⊢
        rw [show reverseParts (⟨p.id, take p.remaining x⟩ :: allocateParts c (x - take p.remaining x) ps)
            = ⟨p.id, -take p.remaining x⟩ :: reverseParts (allocateParts c (x - take p.remaining x) ps)
          from rfl]
        simp only [applyParts]
        have hrest : ∀ r ∈ (allocate c (x - take p.remaining x) ps).1,
            r.id ≠ p.id := by
          intro r hr e
          have hm : r.id ∈ ((allocate c (x - take p.remaining x) ps).1).map (·.id) :=
            List.mem_map.mpr ⟨r, hr, rfl⟩
          rw [allocate_map (·.id) (fun _ _ => rfl)] at hm
          exact hn.1 (e ▸ hm)
        have hq := addPaid_cons_eq (-take p.remaining x)
          { p with paid := p.paid + take p.remaining x } (l := (allocate c (x - take p.remaining x) ps).1) hrest
        simp only at hq
        rw [hq, applyParts_cons_skip _
          { p with paid := p.paid + take p.remaining x + -take p.remaining x } _
          (fun pt hpt => hskip _ pt hpt), this]
        congr 1
        cases p; simp; omega
    · rw [allocateParts_cons_other h, allocate_cons_other h]
      have := ih x hn.2
      simp only [undoParts] at this ⊢
      rw [applyParts_cons_skip _ _ _ (hskip _), this]

theorem totalParts_allocate (c : Nat) (x : Cents) (l : List DuePayment) :
    totalParts (allocateParts c x l) + (allocate c x l).2 = x := by
  induction l generalizing x with
  | nil => simp [allocateParts, allocate, totalParts]
  | cons p ps ih =>
    by_cases h : p.contractId = c
    · rw [allocateParts_cons_same h, allocate_cons_same h]
      have := ih (x - take p.remaining x)
      split
      · simp only; omega
      · simp only [totalParts, List.map_cons, List.sum_cons] at this ⊢; omega
    · rw [allocateParts_cons_other h, allocate_cons_other h]; exact ih x

theorem addPaid_totals (id : Nat) (t : Cents) (l : List DuePayment)
    (hn : (l.map (·.id)).Nodup) (hid : id ∈ l.map (·.id)) :
    totalPaid (addPaid id t l) = totalPaid l + t ∧
    totalRemaining (addPaid id t l) = totalRemaining l - t := by
  induction l with
  | nil => simp at hid
  | cons r rs ih =>
    simp only [List.map_cons, List.nodup_cons] at hn
    by_cases hr : r.id = id
    · subst hr
      rw [addPaid_cons_eq _ _ (no_other_with_id hn.1)]
      simp only [totalPaid_cons, totalRemaining_cons, DuePayment.remaining]
      constructor <;> omega
    · have hid' : id ∈ rs.map (·.id) := by
        rcases List.mem_cons.mp hid with e | e
        · exact absurd e.symm hr
        · exact e
      rw [addPaid_cons_ne _ _ hr]
      have := ih hn.2 hid'
      simp only [totalPaid_cons, totalRemaining_cons]
      constructor <;> omega

theorem applyParts_totals (parts : List Part) (l : List DuePayment)
    (hn : (l.map (·.id)).Nodup) (hid : ∀ pt ∈ parts, pt.dueId ∈ l.map (·.id)) :
    totalPaid (applyParts parts l) = totalPaid l + totalParts parts ∧
    totalRemaining (applyParts parts l) = totalRemaining l - totalParts parts := by
  induction parts generalizing l with
  | nil => simp [applyParts, totalParts]
  | cons pt pts ih =>
    have hids := addPaid_map (·.id) (fun _ _ => rfl) pt.dueId pt.cents l
    have h1 := addPaid_totals pt.dueId pt.cents l hn (hid pt (by simp))
    have h2 := ih (addPaid pt.dueId pt.cents l) (hids ▸ hn)
      (fun pt' hp => hids ▸ hid pt' (by simp [hp]))
    simp only [applyParts, totalParts, List.map_cons, List.sum_cons] at h2 ⊢
    constructor <;> omega

theorem totalParts_reverse (parts : List Part) :
    totalParts (reverseParts parts) = - totalParts parts := by
  induction parts with
  | nil => simp [reverseParts, totalParts]
  | cons pt pts ih =>
    simp only [reverseParts, totalParts, List.map_cons, List.sum_cons] at ih ⊢; omega

theorem consistent_perm {l₁ l₂ : List DuePayment} (h : l₁.Perm l₂)
    (hc : Consistent l₂) : Consistent l₁ :=
  ⟨(h.map _).nodup_iff.mpr hc.1, fun p hp => hc.2 p (h.mem_iff.mp hp)⟩

/-! ## Requirements -/

/-- R27. The parts account for the whole payment: the parts plus the
unallocated credit equal the payment. -/
theorem paymentParts_total (c : Nat) (x : Cents) (dues : List DuePayment) :
    totalParts (paymentParts c x dues) + (recordPayment c x dues).2 = x :=
  totalParts_allocate c x (sortByDue dues)

/-- R28. The parts say exactly what recording the payment did: adding each
part to its due payment gives the due payments after recording. -/
theorem paymentParts_describe (c : Nat) (x : Cents) (dues : List DuePayment)
    (h : Consistent dues) :
    applyParts (paymentParts c x dues) (sortByDue dues) = (recordPayment c x dues).1 :=
  applyParts_allocate c x (sortByDue dues) ((sortByDue_perm dues).map _ |>.nodup_iff.mpr h.1)

/-- R29. Undoing a payment straight after recording it is always allowed and
gives back the due payments exactly as they were. -/
theorem undoPayment_after_record (c : Nat) (x : Cents) (dues : List DuePayment)
    (h : Consistent dues) :
    undoPayment (paymentParts c x dues) (recordPayment c x dues).1
      = some (sortByDue dues) := by
  have hs : Consistent (sortByDue dues) := consistent_perm (sortByDue_perm dues) h
  have hu : undoParts (paymentParts c x dues) (recordPayment c x dues).1 = sortByDue dues :=
    undoParts_allocate c x (sortByDue dues) hs.1
  have hids : ∀ pt ∈ paymentParts c x dues,
      pt.dueId ∈ (recordPayment c x dues).1.map (·.id) := by
    intro pt hpt
    unfold recordPayment
    rw [allocate_map (·.id) (fun _ _ => rfl)]
    exact allocateParts_ids c x _ pt hpt
  unfold undoPayment
  rw [hu, if_pos ⟨hids, hs⟩]

/-- R30. A payment can be undone exactly when every due payment it was
applied to still exists and taking the parts back leaves the data consistent. -/
theorem undoPayment_allowed_iff (parts : List Part) (dues : List DuePayment) :
    (undoPayment parts dues).isSome
      ↔ (∀ pt ∈ parts, pt.dueId ∈ dues.map (·.id)) ∧ Consistent (undoParts parts dues) := by
  unfold undoPayment
  split <;> simp_all

/-- R31. Undoing a payment keeps the data consistent, changes nothing about
any due payment except the amount paid, lowers the total paid by exactly the
parts, and raises the total still unpaid by the same. -/
theorem undoPayment_spec (parts : List Part) (dues res : List DuePayment)
    (h : Consistent dues) (hr : undoPayment parts dues = some res) :
    Consistent res ∧
    res.map DuePayment.terms = dues.map DuePayment.terms ∧
    totalPaid res = totalPaid dues - totalParts parts ∧
    totalRemaining res = totalRemaining dues + totalParts parts := by
  unfold undoPayment at hr
  split at hr
  case isFalse => simp at hr
  rename_i hok
  cases hr
  have hids : ∀ pt ∈ reverseParts parts, pt.dueId ∈ dues.map (·.id) := by
    intro pt hpt
    obtain ⟨pt', h', e⟩ := reverseParts_ids _ pt hpt
    exact e ▸ hok.1 pt' h'
  have ht := applyParts_totals (reverseParts parts) dues h.1 hids
  rw [totalParts_reverse] at ht
  refine ⟨hok.2, applyParts_map _ (fun _ _ => rfl) _ _, ?_, ?_⟩
  · simp only [undoParts]; omega
  · simp only [undoParts]; omega

end ProvedPayments
