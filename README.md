# Proved Payments

A recurring-payments tracker whose calculations are proved correct in Lean 4.
It is a rewrite of the `recurring_payments` prototype, which stays as the
reference for features.

## Layout

- `ProvedPayments/Model.lean`: data model.
- `ProvedPayments/Forecast.lean`: forecast and outstanding amount, with one
  theorem per requirement.
- `ProvedPayments/Payment.lean`: recording an actual payment, with carry-over
  to the contract's next due payment.
- `ProvedPayments/Date.lean`: calendar dates and their day numbers.
- `ProvedPayments/Ffi.lean`: the functions the shell calls. No logic.
- `REQUIREMENTS.md`: the requirements in plain language, each linked to its
  theorem, and what is not covered by proofs.
- `shell/`: Rust program that calls the Lean core. For now a command-line
  demo; the window and database from the prototype are not ported yet.

## Check the proofs

    lake build

A proof with a gap does not build. To see what a theorem rests on:

    echo 'import ProvedPayments
    #print axioms ProvedPayments.forecast_step' > /tmp/Check.lean
    lake env lean /tmp/Check.lean

## Run the demo

    lake build ProvedPayments:static
    cd shell
    cargo run
    cargo test

The shell links the Lean runtime from the local Lean toolchain, so it only
runs on a machine with Lean installed. A self-contained binary is future work.

## Workflow for a new feature

1. Write the request in plain language.
2. Add it to `REQUIREMENTS.md` with a worked example and get sign-off.
3. State it as a Lean theorem.
4. Implement in Lean and prove the theorem.
5. Expose it in `Ffi.lean` and use it from the shell.
