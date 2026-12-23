import ProvedPayments.Model

/-!
# Calendar dates

Conversion between calendar dates (proleptic Gregorian calendar) and day
numbers. Day 0 is 1 January 1970.

The computation counts years from 1 March, so that the leap day is the last
day of its year, and works in 400-year cycles of 146097 days.
-/

namespace ProvedPayments

/-- A calendar date. -/
structure Date where
  year : Int
  month : Int
  day : Int
  deriving Repr, DecidableEq

/-- Gregorian leap year rule. -/
def IsLeap (y : Int) : Prop := y % 4 = 0 ∧ (y % 100 ≠ 0 ∨ y % 400 = 0)

instance (y : Int) : Decidable (IsLeap y) :=
  inferInstanceAs (Decidable (y % 4 = 0 ∧ (y % 100 ≠ 0 ∨ y % 400 = 0)))

/-- Number of days in month `m` of year `y`. -/
def daysInMonth (y m : Int) : Int :=
  if m = 2 then (if IsLeap y then 29 else 28)
  else if m = 4 ∨ m = 6 ∨ m = 9 ∨ m = 11 then 30
  else 31

/-- The date exists in the calendar. -/
def Date.Valid (dt : Date) : Prop :=
  1 ≤ dt.month ∧ dt.month ≤ 12 ∧ 1 ≤ dt.day ∧ dt.day ≤ daysInMonth dt.year dt.month

instance (dt : Date) : Decidable dt.Valid :=
  inferInstanceAs (Decidable (1 ≤ dt.month ∧ dt.month ≤ 12 ∧ 1 ≤ dt.day ∧
    dt.day ≤ daysInMonth dt.year dt.month))

/-- The following calendar date. -/
def Date.next (dt : Date) : Date :=
  if dt.day < daysInMonth dt.year dt.month then { dt with day := dt.day + 1 }
  else if dt.month < 12 then ⟨dt.year, dt.month + 1, 1⟩
  else ⟨dt.year + 1, 1, 1⟩

/-- `a` is an earlier calendar date than `b`. -/
def Date.Before (a b : Date) : Prop :=
  a.year < b.year ∨ (a.year = b.year ∧ (a.month < b.month ∨ (a.month = b.month ∧ a.day < b.day)))

/-! ## Date to day number -/

/-- The year counted from 1 March: January and February belong to the
previous year. -/
def shiftedYear (dt : Date) : Int := if dt.month ≤ 2 then dt.year - 1 else dt.year

/-- The month counted from March = 0 to February = 11. -/
def monthIndex (dt : Date) : Int := if dt.month ≤ 2 then dt.month + 9 else dt.month - 3

/-- Days since 1 March of the shifted year. -/
def dayOfYear (dt : Date) : Int := (153 * monthIndex dt + 2) / 5 + dt.day - 1

/-- Days since the start of the 400-year cycle. -/
def dayOfEra (yoe doy : Int) : Int := yoe * 365 + yoe / 4 - yoe / 100 + doy

/-- The day number of a date. -/
def Date.toDay (dt : Date) : Day :=
  shiftedYear dt / 400 * 146097
    + dayOfEra (shiftedYear dt % 400) (dayOfYear dt) - 719468

/-! ## Day number to date -/

/-- Century within the 400-year cycle, 0 to 3. -/
def centuryOf (doe : Int) : Int := if doe / 36524 ≤ 3 then doe / 36524 else 3

/-- Four-year block within the century, 0 to 24. -/
def blockOf (doe : Int) : Int := (doe - centuryOf doe * 36524) / 1461

/-- Year within the four-year block, 0 to 3. -/
def yearOfBlock (doe : Int) : Int :=
  let n := (doe - centuryOf doe * 36524) % 1461
  if n / 365 ≤ 3 then n / 365 else 3

/-- Year within the 400-year cycle, 0 to 399. -/
def yearInEra (doe : Int) : Int := 100 * centuryOf doe + 4 * blockOf doe + yearOfBlock doe

/-- Days since 1 March of that year. -/
def dayInYear (doe : Int) : Int :=
  (doe - centuryOf doe * 36524) % 1461 - yearOfBlock doe * 365

/-- The date that is `doy` days after 1 March of shifted year `y`. -/
def Date.ofShifted (y doy : Int) : Date :=
  let mp := (5 * doy + 2) / 153
  let m := if mp < 10 then mp + 3 else mp - 9
  ⟨y + (if m ≤ 2 then 1 else 0), m, doy - (153 * mp + 2) / 5 + 1⟩

/-- The date with a given day number. -/
def Date.ofDay (n : Day) : Date :=
  let z := n + 719468
  Date.ofShifted (z / 146097 * 400 + yearInEra (z % 146097)) (dayInYear (z % 146097))

/-! ## Helper lemmas -/

theorem isLeap_add_cycle (e y : Int) : IsLeap (e * 400 + y) ↔ IsLeap y := by
  unfold IsLeap; omega

/-- Recovering century, block and year from a day of the cycle. -/
theorem era_stage (c q a doy doe : Int) (hc0 : 0 ≤ c) (hc : c ≤ 3) (hq0 : 0 ≤ q)
    (hq : q ≤ 24) (ha0 : 0 ≤ a) (ha : a ≤ 3) (hd0 : 0 ≤ doy) (hd : doy ≤ 365)
    (hleap : doy = 365 → a = 3 ∧ (q < 24 ∨ c = 3))
    (hdoe : doe = 36524 * c + 1461 * q + 365 * a + doy) :
    centuryOf doe = c ∧ blockOf doe = q ∧ yearOfBlock doe = a ∧ dayInYear doe = doy := by
  have h1 : centuryOf doe = c := by unfold centuryOf; split <;> omega
  have h2 : doe - centuryOf doe * 36524 = 1461 * q + 365 * a + doy := by rw [h1]; omega
  have h3 : blockOf doe = q := by unfold blockOf; rw [h2]; omega
  have h4 : (doe - centuryOf doe * 36524) % 1461 = 365 * a + doy := by rw [h2]; omega
  have h5 : yearOfBlock doe = a := by
    unfold yearOfBlock; simp only; rw [h4]; split <;> omega
  refine ⟨h1, h3, h5, ?_⟩
  unfold dayInYear; rw [h4, h5]; omega

/-- Splitting a day of the cycle into year and day of year, and back. -/
theorem era_of_parts (yoe doy : Int) (h0 : 0 ≤ yoe) (h1 : yoe ≤ 399)
    (hd0 : 0 ≤ doy) (hd : doy ≤ 365) (hleap : doy = 365 → IsLeap (yoe + 1)) :
    0 ≤ dayOfEra yoe doy ∧ dayOfEra yoe doy < 146097 ∧
    yearInEra (dayOfEra yoe doy) = yoe ∧ dayInYear (dayOfEra yoe doy) = doy := by
  obtain ⟨c, q, a, hc0, hc, hq0, hq, ha0, ha, rfl⟩ :
      ∃ c q a : Int, 0 ≤ c ∧ c ≤ 3 ∧ 0 ≤ q ∧ q ≤ 24 ∧ 0 ≤ a ∧ a ≤ 3 ∧
        yoe = 100 * c + 4 * q + a :=
    ⟨yoe / 100, (yoe % 100) / 4, yoe % 4, by omega, by omega, by omega, by omega,
      by omega, by omega, by omega⟩
  have hl : doy = 365 → a = 3 ∧ (q < 24 ∨ c = 3) := by
    intro h; have := hleap h; unfold IsLeap at this
    have hcc : c = 0 ∨ c = 1 ∨ c = 2 ∨ c = 3 := by omega
    rcases hcc with rfl | rfl | rfl | rfl <;> omega
  have he : dayOfEra (100 * c + 4 * q + a) doy = 36524 * c + 1461 * q + 365 * a + doy := by
    unfold dayOfEra; omega
  obtain ⟨s1, s2, s3, s4⟩ := era_stage c q a doy _ hc0 hc hq0 hq ha0 ha hd0 hd hl he
  refine ⟨by omega, ?_, ?_, s4⟩
  · have := hl; omega
  · unfold yearInEra; rw [s1, s2, s3]

theorem parts_of_era (doe : Int) (h0 : 0 ≤ doe) (h1 : doe < 146097) :
    0 ≤ yearInEra doe ∧ yearInEra doe ≤ 399 ∧
    0 ≤ dayInYear doe ∧ dayInYear doe ≤ 365 ∧
    (dayInYear doe = 365 → IsLeap (yearInEra doe + 1)) ∧
    dayOfEra (yearInEra doe) (dayInYear doe) = doe := by
  have hc0 : 0 ≤ centuryOf doe ∧ centuryOf doe ≤ 3 := by unfold centuryOf; split <;> omega
  have hn1 : 0 ≤ doe - centuryOf doe * 36524 ∧ doe - centuryOf doe * 36524 ≤ 36524 ∧
      (doe - centuryOf doe * 36524 = 36524 → centuryOf doe = 3) := by
    unfold centuryOf; split <;> omega
  have hq : blockOf doe = (doe - centuryOf doe * 36524) / 1461 := rfl
  have ha : yearOfBlock doe =
      if ((doe - centuryOf doe * 36524) % 1461) / 365 ≤ 3
      then ((doe - centuryOf doe * 36524) % 1461) / 365 else 3 := rfl
  have hy : yearInEra doe = 100 * centuryOf doe + 4 * blockOf doe + yearOfBlock doe := rfl
  have hd : dayInYear doe = (doe - centuryOf doe * 36524) % 1461 - yearOfBlock doe * 365 := rfl
  generalize centuryOf doe = c at *
  generalize hn1g : doe - c * 36524 = n1 at *
  obtain ⟨q, r, hr0, hr1, hn1qr, hdiv, hmod⟩ :
      ∃ q r : Int, 0 ≤ r ∧ r < 1461 ∧ n1 = 1461 * q + r ∧ n1 / 1461 = q ∧ n1 % 1461 = r :=
    ⟨n1 / 1461, n1 % 1461, by omega, by omega, by omega, rfl, rfl⟩
  rw [hdiv] at hq
  rw [hmod] at ha hd
  rw [hq] at hy
  generalize yearOfBlock doe = a at *
  rw [hy, hd]
  have ha' : 0 ≤ a ∧ a ≤ 3 ∧ 0 ≤ r - a * 365 ∧ r - a * 365 ≤ 365 ∧
      (r - a * 365 = 365 → a = 3) := by rw [ha]; split <;> omega
  have hq0 : 0 ≤ q ∧ q ≤ 24 := by omega
  have hcc : c = 0 ∨ c = 1 ∨ c = 2 ∨ c = 3 := by omega
  refine ⟨by omega, by omega, by omega, by omega, ?_, ?_⟩
  · intro h; unfold IsLeap
    rcases hcc with rfl | rfl | rfl | rfl <;> omega
  · have e1 : (100 * c + 4 * q + a) / 4 = 25 * c + q := by omega
    have e2 : (100 * c + 4 * q + a) / 100 = c := by omega
    unfold dayOfEra; rw [e1, e2]; omega

theorem monthIndex_cases (mp : Int) (h0 : 0 ≤ mp) (h1 : mp ≤ 11) :
    mp = 0 ∨ mp = 1 ∨ mp = 2 ∨ mp = 3 ∨ mp = 4 ∨ mp = 5 ∨ mp = 6 ∨ mp = 7 ∨ mp = 8 ∨
      mp = 9 ∨ mp = 10 ∨ mp = 11 := by omega

/-- Recovering month and day from the day of the year. -/
theorem month_core (mp d doy : Int) (h0 : 0 ≤ mp) (h1 : mp ≤ 11) (hd1 : 1 ≤ d)
    (hd : d ≤ 31) (h30 : (mp = 1 ∨ mp = 3 ∨ mp = 6 ∨ mp = 8) → d ≤ 30)
    (hfeb : mp = 11 → d ≤ 29) (hdoy : doy = (153 * mp + 2) / 5 + d - 1) :
    (5 * doy + 2) / 153 = mp ∧ doy - (153 * mp + 2) / 5 + 1 = d ∧ 0 ≤ doy ∧ doy ≤ 365 ∧
      (doy = 365 → mp = 11 ∧ d = 29) := by
  rcases monthIndex_cases mp h0 h1 with
    rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl <;> omega

/-- From a valid date to year and day of year, and back. -/
theorem shifted_of_date (dt : Date) (h : dt.Valid) :
    0 ≤ dayOfYear dt ∧ dayOfYear dt ≤ 365 ∧
    (dayOfYear dt = 365 → IsLeap (shiftedYear dt + 1)) ∧
    Date.ofShifted (shiftedYear dt) (dayOfYear dt) = dt := by
  obtain ⟨y, m, d⟩ := dt
  simp only [Date.Valid, daysInMonth, IsLeap] at h
  obtain ⟨hm1, hm12, hd1, hdm⟩ := h
  have hmi : monthIndex ⟨y, m, d⟩ = if m ≤ 2 then m + 9 else m - 3 := rfl
  have hsy : shiftedYear ⟨y, m, d⟩ = if m ≤ 2 then y - 1 else y := rfl
  have hdoy : dayOfYear ⟨y, m, d⟩ = (153 * monthIndex ⟨y, m, d⟩ + 2) / 5 + d - 1 := rfl
  generalize monthIndex ⟨y, m, d⟩ = mp at *
  generalize dayOfYear ⟨y, m, d⟩ = doy at *
  generalize shiftedYear ⟨y, m, d⟩ = sy at *
  have hmp : 0 ≤ mp ∧ mp ≤ 11 := by rw [hmi]; split <;> omega
  have hmm : m = if mp < 10 then mp + 3 else mp - 9 := by
    rw [hmi]; (repeat' split) <;> omega
  have hd31 : d ≤ 31 := by
    (repeat' split at hdm) <;> omega
  have h30 : (mp = 1 ∨ mp = 3 ∨ mp = 6 ∨ mp = 8) → d ≤ 30 := by
    intro hh
    have : m = 4 ∨ m = 6 ∨ m = 9 ∨ m = 11 := by rw [hmi] at hh; split at hh <;> omega
    (repeat' split at hdm) <;> omega
  have hfeb : mp = 11 → d ≤ 29 ∧ (d = 29 → y % 4 = 0 ∧ (y % 100 ≠ 0 ∨ y % 400 = 0)) := by
    intro hh
    have hm2 : m = 2 := by rw [hmi] at hh; split at hh <;> omega
    rw [if_pos hm2] at hdm
    split at hdm
    · exact ⟨hdm, fun _ => by assumption⟩
    · exact ⟨by omega, fun h29 => by omega⟩
  obtain ⟨k1, k2, k3, k4, k5⟩ :=
    month_core mp d doy hmp.1 hmp.2 hd1 hd31 h30 (fun hh => (hfeb hh).1) hdoy
  refine ⟨k3, k4, ?_, ?_⟩
  · intro h365
    obtain ⟨e1, e2⟩ := k5 h365
    have hm2 : m = 2 := by rw [hmm]; split <;> omega
    have hy : sy + 1 = y := by rw [hsy]; split <;> omega
    rw [hy]; exact (hfeb e1).2 e2
  · simp only [Date.ofShifted, Date.mk.injEq]
    rw [k1, ← hmm]
    refine ⟨?_, rfl, k2⟩
    rw [hsy]; (repeat' split) <;> omega

theorem date_of_shifted (y doy : Int) (h0 : 0 ≤ doy) (h1 : doy ≤ 365)
    (hleap : doy = 365 → IsLeap (y + 1)) :
    (Date.ofShifted y doy).Valid ∧
    shiftedYear (Date.ofShifted y doy) = y ∧ dayOfYear (Date.ofShifted y doy) = doy := by
  obtain ⟨mp, hdef⟩ : ∃ mp : Int, (5 * doy + 2) / 153 = mp := ⟨_, rfl⟩
  have hmp := monthIndex_cases mp (by omega) (by omega)
  have hrange : 153 * mp ≤ 5 * doy + 2 ∧ 5 * doy + 2 < 153 * mp + 153 := by omega
  simp only [Date.ofShifted, Date.Valid, daysInMonth, shiftedYear, dayOfYear, monthIndex,
    IsLeap, hdef] at hleap ⊢
  clear hdef
  rcases hmp with rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl
  all_goals simp
  all_goals (try split)
  all_goals omega

/-- Day number, before shifting the origin, of 1 March of shifted year `sy`. -/
def yearStart (sy : Int) : Int := sy / 400 * 146097 + dayOfEra (sy % 400) 0

theorem toDay_eq_yearStart (dt : Date) :
    dt.toDay = yearStart (shiftedYear dt) + dayOfYear dt - 719468 := by
  unfold Date.toDay yearStart dayOfEra; omega

theorem yearStart_closed (sy : Int) :
    yearStart sy = 365 * sy + sy / 4 - sy / 100 + sy / 400 := by
  obtain ⟨e, y, hy0, hy1, rfl⟩ : ∃ e y : Int, 0 ≤ y ∧ y ≤ 399 ∧ sy = e * 400 + y :=
    ⟨sy / 400, sy % 400, by omega, by omega, by omega⟩
  have e1 : (e * 400 + y) / 400 = e := by omega
  have e2 : (e * 400 + y) % 400 = y := by omega
  have e3 : (e * 400 + y) / 4 = e * 100 + y / 4 := by omega
  have e4 : (e * 400 + y) / 100 = e * 4 + y / 100 := by omega
  unfold yearStart dayOfEra
  rw [e1, e2, e3, e4]; omega

/-- A shifted year has 365 days, or 366 when the following calendar year is
a leap year. -/
theorem yearStart_succ (sy : Int) :
    yearStart (sy + 1) = yearStart sy + 365 + (if IsLeap (sy + 1) then 1 else 0) := by
  rw [yearStart_closed, yearStart_closed]
  unfold IsLeap
  split <;> omega

theorem yearStart_mono (a b : Int) (h : a ≤ b) : yearStart a ≤ yearStart b := by
  rw [yearStart_closed, yearStart_closed]; omega

/-- Facts about month index and day that follow from a date being valid. -/
theorem valid_index (dt : Date) (h : dt.Valid) :
    0 ≤ monthIndex dt ∧ monthIndex dt ≤ 11 ∧ 1 ≤ dt.day ∧ dt.day ≤ 31 ∧
    ((monthIndex dt = 1 ∨ monthIndex dt = 3 ∨ monthIndex dt = 6 ∨ monthIndex dt = 8) →
      dt.day ≤ 30) ∧
    (monthIndex dt = 11 → dt.day ≤ 29) := by
  obtain ⟨y, m, d⟩ := dt
  simp only [Date.Valid, daysInMonth] at h
  obtain ⟨hm1, hm12, hd1, hdm⟩ := h
  simp only [monthIndex]
  refine ⟨by split <;> omega, by split <;> omega, hd1, ?_, ?_, ?_⟩
  · (repeat' split at hdm) <;> omega
  · intro hh
    have : m = 4 ∨ m = 6 ∨ m = 9 ∨ m = 11 := by split at hh <;> omega
    (repeat' split at hdm) <;> omega
  · intro hh
    have : m = 2 := by split at hh <;> omega
    (repeat' split at hdm) <;> omega

/-- Within a shifted year, a later month and day is a later day of the year. -/
theorem doy_lt (mp1 d1 mp2 d2 : Int) (h0 : 0 ≤ mp1) (h1 : mp1 ≤ 11) (hd1 : 1 ≤ d1)
    (hd : d1 ≤ 31) (h30 : (mp1 = 1 ∨ mp1 = 3 ∨ mp1 = 6 ∨ mp1 = 8) → d1 ≤ 30)
    (hfeb : mp1 = 11 → d1 ≤ 29) (h2 : mp2 ≤ 11) (hd2 : 1 ≤ d2)
    (h : mp1 < mp2 ∨ (mp1 = mp2 ∧ d1 < d2)) :
    (153 * mp1 + 2) / 5 + d1 - 1 < (153 * mp2 + 2) / 5 + d2 - 1 := by
  rcases monthIndex_cases mp1 h0 h1 with
    rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl <;> omega

/-- An earlier date is in an earlier shifted year, or earlier in the same one. -/
theorem shifted_lex (a b : Date) (ha : a.Valid) (hb : b.Valid) (h : a.Before b) :
    shiftedYear a < shiftedYear b ∨
      (shiftedYear a = shiftedYear b ∧ dayOfYear a < dayOfYear b) := by
  obtain ⟨a0, a1, a2, a3, a4, a5⟩ := valid_index a ha
  obtain ⟨b0, b1, b2, b3, b4, b5⟩ := valid_index b hb
  have hlex : shiftedYear a < shiftedYear b ∨ (shiftedYear a = shiftedYear b ∧
      (monthIndex a < monthIndex b ∨ (monthIndex a = monthIndex b ∧ a.day < b.day))) := by
    have ham := ha.1
    have ham' := ha.2.1
    have hbm := hb.1
    have hbm' := hb.2.1
    unfold Date.Before at h
    unfold shiftedYear monthIndex
    (repeat' split) <;> omega
  rcases hlex with h1 | ⟨h1, h2⟩
  · exact Or.inl h1
  · exact Or.inr ⟨h1, doy_lt _ _ _ _ a0 a1 a2 a3 a4 a5 b1 b2 h2⟩

theorem date_trichotomy (a b : Date) : a = b ∨ a.Before b ∨ b.Before a := by
  obtain ⟨y1, m1, d1⟩ := a
  obtain ⟨y2, m2, d2⟩ := b
  simp only [Date.Before, Date.mk.injEq]
  omega

theorem toDay_lt_of_before (a b : Date) (ha : a.Valid) (hb : b.Valid) (h : a.Before b) :
    a.toDay < b.toDay := by
  rw [toDay_eq_yearStart, toDay_eq_yearStart]
  obtain ⟨a1, a2, a3, _⟩ := shifted_of_date a ha
  obtain ⟨b1, _, _, _⟩ := shifted_of_date b hb
  rcases shifted_lex a b ha hb h with h1 | ⟨h1, h2⟩
  · have s1 := yearStart_succ (shiftedYear a)
    have s2 := yearStart_mono (shiftedYear a + 1) (shiftedYear b) (by omega)
    split at s1
    · omega
    · have : dayOfYear a ≠ 365 := fun e => by have := a3 e; contradiction
      omega
  · rw [h1]; omega

/-! ## Requirements -/

/-- R13. Converting a valid date to a day number and back gives the same date. -/
theorem Date.ofDay_toDay (dt : Date) (h : dt.Valid) : Date.ofDay dt.toDay = dt := by
  obtain ⟨a1, a2, a3, a4⟩ := shifted_of_date dt h
  have hl : dayOfYear dt = 365 → IsLeap (shiftedYear dt % 400 + 1) := by
    intro h'; have := a3 h'; unfold IsLeap at *; omega
  obtain ⟨b1, b2, b3, b4⟩ :=
    era_of_parts (shiftedYear dt % 400) (dayOfYear dt) (by omega) (by omega) a1 a2 hl
  unfold Date.ofDay Date.toDay
  simp only
  generalize dayOfEra (shiftedYear dt % 400) (dayOfYear dt) = doe at *
  have z1 : (shiftedYear dt / 400 * 146097 + doe - 719468 + 719468) / 146097
      = shiftedYear dt / 400 := by omega
  have z2 : (shiftedYear dt / 400 * 146097 + doe - 719468 + 719468) % 146097 = doe := by
    omega
  rw [z1, z2, b3, b4]
  have z3 : shiftedYear dt / 400 * 400 + shiftedYear dt % 400 = shiftedYear dt := by omega
  rw [z3]; exact a4

/-- R14. Every day number is the number of exactly one valid date: converting
a day number to a date gives a date that exists, and converting back gives the
same number. -/
theorem Date.toDay_ofDay (n : Day) : (Date.ofDay n).Valid ∧ (Date.ofDay n).toDay = n := by
  obtain ⟨e, doe, hd0, hd1, hz, hdiv, hmod⟩ :
      ∃ e doe : Int, 0 ≤ doe ∧ doe < 146097 ∧ n + 719468 = e * 146097 + doe ∧
        (n + 719468) / 146097 = e ∧ (n + 719468) % 146097 = doe :=
    ⟨(n + 719468) / 146097, (n + 719468) % 146097, by omega, by omega, by omega, rfl, rfl⟩
  obtain ⟨p1, p2, p3, p4, p5, p6⟩ := parts_of_era doe hd0 hd1
  have hl : dayInYear doe = 365 → IsLeap (e * 400 + yearInEra doe + 1) := by
    intro h'; have := p5 h'; unfold IsLeap at *; omega
  obtain ⟨q1, q2, q3⟩ := date_of_shifted (e * 400 + yearInEra doe) (dayInYear doe) p3 p4 hl
  have hof : Date.ofDay n = Date.ofShifted (e * 400 + yearInEra doe) (dayInYear doe) := by
    unfold Date.ofDay; simp only; rw [hdiv, hmod]
  rw [hof]
  refine ⟨q1, ?_⟩
  unfold Date.toDay
  rw [q2, q3]
  have z1 : (e * 400 + yearInEra doe) / 400 = e := by omega
  have z2 : (e * 400 + yearInEra doe) % 400 = yearInEra doe := by omega
  rw [z1, z2, p6]; omega

/-- R15. Dates and day numbers are in the same order: an earlier date has a
smaller day number, and a smaller day number belongs to an earlier date. -/
theorem Date.before_iff_toDay_lt (a b : Date) (ha : a.Valid) (hb : b.Valid) :
    a.Before b ↔ a.toDay < b.toDay := by
  constructor
  · exact toDay_lt_of_before a b ha hb
  · intro h
    rcases date_trichotomy a b with rfl | h1 | h1
    · omega
    · exact h1
    · have := toDay_lt_of_before b a hb ha h1; omega

/-- R16. The day after a valid date is a valid date, and its day number is one
more. -/
theorem Date.toDay_next (dt : Date) (h : dt.Valid) :
    dt.next.Valid ∧ dt.next.toDay = dt.toDay + 1 := by
  obtain ⟨y, m, d⟩ := dt
  simp only [Date.Valid, daysInMonth] at h
  obtain ⟨hm1, hm12, hd1, hdm⟩ := h
  rw [toDay_eq_yearStart, toDay_eq_yearStart]
  have ys := yearStart_succ (y - 1)
  rw [show y - 1 + 1 = y by omega] at ys
  have hm : m = 1 ∨ m = 2 ∨ m = 3 ∨ m = 4 ∨ m = 5 ∨ m = 6 ∨ m = 7 ∨ m = 8 ∨ m = 9 ∨
      m = 10 ∨ m = 11 ∨ m = 12 := by omega
  simp only [Date.next, Date.Valid, daysInMonth]
  rcases hm with rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl
  all_goals simp only [IsLeap] at hdm ys ⊢
  all_goals simp at hdm ⊢
  all_goals (repeat' split)
  all_goals simp_all [shiftedYear, monthIndex, dayOfYear]
  all_goals omega

/-- R17. Day 0 is 1 January 1970. -/
theorem Date.toDay_origin : (⟨1970, 1, 1⟩ : Date).toDay = 0 := by decide

/-- R17. Further fixed points, checked against published calendars. -/
theorem Date.toDay_examples :
    (⟨2000, 2, 29⟩ : Date).toDay = 11016 ∧ (⟨2000, 3, 1⟩ : Date).toDay = 11017 ∧
    (⟨2026, 12, 22⟩ : Date).toDay = 20809 ∧ (⟨1969, 12, 31⟩ : Date).toDay = -1 := by
  decide

end ProvedPayments
