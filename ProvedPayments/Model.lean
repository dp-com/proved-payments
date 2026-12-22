/-!
# Data model

Money is a whole number of cents. Dates are whole day numbers; the shell
converts calendar dates to day numbers and back.

Sign convention: a positive amount is money coming into the account, a
negative amount is money leaving it.
-/

namespace ProvedPayments

/-- An amount of money in cents. Negative means money leaving the account.
This is a notation for `Int`, so arithmetic tactics see plain integers. -/
scoped notation "Cents" => Int

/-- A calendar day, counted as a whole number of days from a fixed origin.
This is a notation for `Int`. -/
scoped notation "Day" => Int

/-- A payment that a contract says is due on a given day. -/
structure DuePayment where
  id : Nat
  contractId : Nat
  /-- The amount due. -/
  amount : Cents
  /-- The day it is due. -/
  dueDay : Day
  /-- How much of it has actually been paid so far. -/
  paid : Cents
  deriving Repr, DecidableEq

/-- The part of a due payment that has not been paid yet. -/
def DuePayment.remaining (p : DuePayment) : Cents := p.amount - p.paid

end ProvedPayments
