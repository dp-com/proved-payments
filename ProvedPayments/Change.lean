import ProvedPayments.Store

/-!
# Changing and removing due payments

A due payment can be removed only while nothing has been paid on it, so no
recorded money disappears. Its amount and due day can be changed as long as
what has already been paid still fits within the new amount.
-/

namespace ProvedPayments

/-- The due payment with the given id, if there is one. -/
def findDue (id : Nat) (dues : List DuePayment) : Option DuePayment :=
  dues.find? (fun p => p.id = id)

/-- Remove the due payment with the given id. Refused (`none`) if there is no
such due payment or something has been paid on it. -/
def removeDue (id : Nat) (dues : List DuePayment) : Option (List DuePayment) :=
  match findDue id dues with
  | some p => if p.paid = 0 then some (dues.filter (fun q => q.id ≠ id)) else none
  | none => none

/-- The same due payment with a new amount and due day. -/
def DuePayment.withTerms (p : DuePayment) (amount : Cents) (dueDay : Day) : DuePayment :=
  { p with amount := amount, dueDay := dueDay }

/-- Change the amount and due day of the due payment with the given id.
Refused (`none`) if there is no such due payment, or if what has been paid
would exceed the new amount or go against its direction. -/
def editDue (id : Nat) (amount : Cents) (dueDay : Day) (dues : List DuePayment) :
    Option (List DuePayment) :=
  match findDue id dues with
  | some p =>
    if WithinDue (p.withTerms amount dueDay) then
      some (dues.map (fun q => if q.id = id then p.withTerms amount dueDay else q))
    else none
  | none => none

/-! ## Helper lemmas -/

theorem findDue_some {id : Nat} {dues : List DuePayment} {p : DuePayment}
    (h : findDue id dues = some p) : p ∈ dues ∧ p.id = id := by
  unfold findDue at h
  exact ⟨List.mem_of_find?_eq_some h, by simpa using List.find?_some h⟩

theorem findDue_of_mem {dues : List DuePayment} (hn : (dues.map (·.id)).Nodup)
    {p : DuePayment} (hp : p ∈ dues) : findDue p.id dues = some p := by
  induction dues with
  | nil => simp at hp
  | cons r rs ih =>
    simp only [List.map_cons, List.nodup_cons] at hn
    simp only [findDue, List.find?_cons]
    by_cases hr : r.id = p.id
    · simp only [hr, decide_true]
      rcases List.mem_cons.mp hp with rfl | hp
      · rfl
      · exact absurd (hr ▸ List.mem_map.mpr ⟨p, hp, rfl⟩) hn.1
    · simp only [hr, decide_false]
      rcases List.mem_cons.mp hp with rfl | hp
      · exact absurd rfl hr
      · exact ih hn.2 hp

theorem filter_other_ids {id : Nat} {l : List DuePayment} (h : ∀ r ∈ l, r.id ≠ id) :
    l.filter (fun q => q.id ≠ id) = l := by
  apply List.filter_eq_self.mpr
  intro a ha; simpa using h a ha

theorem map_other_ids {id : Nat} (q' : DuePayment) {l : List DuePayment}
    (h : ∀ r ∈ l, r.id ≠ id) :
    l.map (fun q => if q.id = id then q' else q) = l := by
  induction l with
  | nil => rfl
  | cons r rs ih =>
    have h1 : r.id ≠ id := h r (by simp)
    have h2 := ih (fun r hr => h r (by simp [hr]))
    simp [h1, h2]

theorem no_other_with_id {r : DuePayment} {rs : List DuePayment}
    (hn : r.id ∉ rs.map (·.id)) : ∀ s ∈ rs, s.id ≠ r.id := by
  intro s hs e
  exact hn (e ▸ List.mem_map.mpr ⟨s, hs, rfl⟩)

theorem outstanding_filter {dues : List DuePayment} (hn : (dues.map (·.id)).Nodup)
    {p : DuePayment} (hp : p ∈ dues) (d : Day) :
    outstanding (dues.filter (fun q => q.id ≠ p.id)) d
      = outstanding dues d - (if p.dueDay ≤ d then p.remaining else 0) := by
  induction dues with
  | nil => simp at hp
  | cons r rs ih =>
    simp only [List.map_cons, List.nodup_cons] at hn
    by_cases hr : r.id = p.id
    · have hpr : p = r := by
        rcases List.mem_cons.mp hp with h | h
        · exact h
        · exact absurd (hr ▸ List.mem_map.mpr ⟨p, h, rfl⟩) hn.1
      subst hpr
      rw [List.filter_cons]
      simp only [ne_eq, not_true_eq_false, decide_false, Bool.false_eq_true, if_false]
      rw [filter_other_ids (no_other_with_id hn.1), outstanding_cons]; omega
    · have hp' : p ∈ rs := by
        rcases List.mem_cons.mp hp with h | h
        · exact absurd (h ▸ rfl) hr
        · exact h
      rw [List.filter_cons]
      simp only [ne_eq, hr, not_false_eq_true, decide_true, if_true]
      rw [outstanding_cons, outstanding_cons, ih hn.2 hp']; omega

theorem outstanding_replace {dues : List DuePayment} (hn : (dues.map (·.id)).Nodup)
    {p : DuePayment} (hp : p ∈ dues) (q' : DuePayment) (d : Day) :
    outstanding (dues.map (fun q => if q.id = p.id then q' else q)) d
      = outstanding dues d - (if p.dueDay ≤ d then p.remaining else 0)
          + (if q'.dueDay ≤ d then q'.remaining else 0) := by
  induction dues with
  | nil => simp at hp
  | cons r rs ih =>
    simp only [List.map_cons, List.nodup_cons] at hn
    by_cases hr : r.id = p.id
    · have hpr : p = r := by
        rcases List.mem_cons.mp hp with h | h
        · exact h
        · exact absurd (hr ▸ List.mem_map.mpr ⟨p, h, rfl⟩) hn.1
      subst hpr
      rw [List.map_cons, map_other_ids q' (no_other_with_id hn.1)]
      simp only [if_true]
      rw [outstanding_cons, outstanding_cons]; omega
    · have hp' : p ∈ rs := by
        rcases List.mem_cons.mp hp with h | h
        · exact absurd (h ▸ rfl) hr
        · exact h
      rw [List.map_cons]
      simp only [hr, if_false]
      rw [outstanding_cons, outstanding_cons, ih hn.2 hp']; omega

/-! ## Requirements -/

/-- R23. A due payment can be removed exactly when it exists and nothing has
been paid on it. -/
theorem removeDue_allowed_iff (dues : List DuePayment) (h : Consistent dues) (id : Nat) :
    (removeDue id dues).isSome ↔ ∃ p ∈ dues, p.id = id ∧ p.paid = 0 := by
  unfold removeDue
  constructor
  · intro hs
    split at hs
    · rename_i p hf
      have := findDue_some hf
      split at hs
      · exact ⟨p, this.1, this.2, by assumption⟩
      · simp at hs
    · simp at hs
  · rintro ⟨p, hp, rfl, hz⟩
    rw [findDue_of_mem h.1 hp]; simp [hz]

/-- R24. Removing a due payment keeps the data consistent, leaves every other
due payment exactly as it was, and changes the forecast by exactly the removed
amount from its due day onwards. -/
theorem removeDue_spec (dues res : List DuePayment) (h : Consistent dues) (id : Nat)
    (hr : removeDue id dues = some res) :
    ∃ p ∈ dues, p.id = id ∧ p.paid = 0 ∧
      Consistent res ∧
      (∀ q, q ∈ res ↔ q ∈ dues ∧ q.id ≠ id) ∧
      totalPaid res = totalPaid dues ∧
      ∀ balance d, forecast balance res d
        = forecast balance dues d - (if p.dueDay ≤ d then p.amount else 0) := by
  unfold removeDue at hr
  split at hr
  case h_2 => simp at hr
  rename_i p hf
  obtain ⟨hp, rfl⟩ := findDue_some hf
  split at hr
  case isFalse => simp at hr
  rename_i hz
  cases hr
  refine ⟨p, hp, rfl, hz, ⟨?_, ?_⟩, ?_, ?_, ?_⟩
  · exact h.1.sublist ((List.filter_sublist).map _)
  · intro q hq; exact h.2 q (List.mem_filter.mp hq).1
  · intro q; simp [List.mem_filter]
  · have hn := h.1
    clear hf h
    induction dues with
    | nil => rfl
    | cons r rs ih =>
      simp only [List.map_cons, List.nodup_cons] at hn
      by_cases hr : r.id = p.id
      · have hpr : p = r := by
          rcases List.mem_cons.mp hp with h | h
          · exact h
          · exact absurd (hr ▸ List.mem_map.mpr ⟨p, h, rfl⟩) hn.1
        subst hpr
        rw [List.filter_cons]
        simp only [ne_eq, not_true_eq_false, decide_false, Bool.false_eq_true, if_false]
        rw [filter_other_ids (no_other_with_id hn.1), totalPaid_cons]; omega
      · have hp' : p ∈ rs := by
          rcases List.mem_cons.mp hp with h | h
          · exact absurd (h ▸ rfl) hr
          · exact h
        rw [List.filter_cons]
        simp only [ne_eq, hr, not_false_eq_true, decide_true, if_true]
        rw [totalPaid_cons, totalPaid_cons, ih hp' hn.2]
  · intro balance d
    simp only [forecast, outstanding_filter h.1 hp, DuePayment.remaining, hz]
    split <;> omega

/-- R25. A due payment's amount and due day can be changed exactly when it
exists and what has been paid on it fits within the new amount. -/
theorem editDue_allowed_iff (dues : List DuePayment) (h : Consistent dues)
    (id : Nat) (amount : Cents) (dueDay : Day) :
    (editDue id amount dueDay dues).isSome
      ↔ ∃ p ∈ dues, p.id = id ∧ WithinDue (p.withTerms amount dueDay) := by
  unfold editDue
  constructor
  · intro hs
    split at hs
    · rename_i p hf
      have := findDue_some hf
      split at hs
      · exact ⟨p, this.1, this.2, by assumption⟩
      · simp at hs
    · simp at hs
  · rintro ⟨p, hp, rfl, hw⟩
    rw [findDue_of_mem h.1 hp]; simp [hw]

/-- R26. Changing a due payment keeps the data consistent, keeps its number,
contract and paid amount, leaves every other due payment exactly as it was,
and changes the forecast by exactly the difference between its old and new
unpaid parts on their due days. -/
theorem editDue_spec (dues res : List DuePayment) (h : Consistent dues)
    (id : Nat) (amount : Cents) (dueDay : Day)
    (hr : editDue id amount dueDay dues = some res) :
    ∃ p ∈ dues, p.id = id ∧
      Consistent res ∧
      (∀ q, q ∈ res ↔ (q ∈ dues ∧ q.id ≠ id) ∨
        q = { id := p.id, contractId := p.contractId, amount := amount,
              dueDay := dueDay, paid := p.paid }) ∧
      totalPaid res = totalPaid dues ∧
      ∀ balance d, forecast balance res d
        = forecast balance dues d - (if p.dueDay ≤ d then p.amount - p.paid else 0)
            + (if dueDay ≤ d then amount - p.paid else 0) := by
  unfold editDue at hr
  split at hr
  case h_2 => simp at hr
  rename_i p hf
  obtain ⟨hp, rfl⟩ := findDue_some hf
  split at hr
  case isFalse => simp at hr
  rename_i hw
  cases hr
  refine ⟨p, hp, rfl, ⟨?_, ?_⟩, ?_, ?_, ?_⟩
  · have : (dues.map (fun q => if q.id = p.id then p.withTerms amount dueDay else q)).map (·.id)
        = dues.map (·.id) := by
      rw [List.map_map]
      apply List.map_congr_left
      intro q _
      simp only [Function.comp]
      split
      · rename_i e; simp [DuePayment.withTerms, e]
      · rfl
    rw [this]; exact h.1
  · intro q hq
    obtain ⟨r, hr, rfl⟩ := List.mem_map.mp hq
    split
    · exact hw
    · exact h.2 r hr
  · intro q
    simp only [List.mem_map]
    constructor
    · rintro ⟨r, hr, rfl⟩
      split
      · right; rfl
      · rename_i e; left; exact ⟨hr, e⟩
    · rintro (⟨hq, hne⟩ | rfl)
      · exact ⟨q, hq, by simp [hne]⟩
      · exact ⟨p, hp, by simp [DuePayment.withTerms]⟩
  · simp only [totalPaid]
    rw [List.map_map]
    congr 1
    apply List.map_congr_left
    intro q hq
    simp only [Function.comp]
    split
    · rename_i e
      have := findDue_of_mem h.1 hq
      rw [e, hf] at this
      cases this; rfl
    · rfl
  · intro balance d
    simp only [forecast, outstanding_replace h.1 hp, DuePayment.remaining, DuePayment.withTerms]
    omega

end ProvedPayments
