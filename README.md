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
- `ProvedPayments/Store.lean`: what must hold of stored data, the check for
  it, and adding a due payment.
- `ProvedPayments/Ffi.lean`: the functions the shell calls. No logic.
- `REQUIREMENTS.md`: the requirements in plain language, each linked to its
  theorem, and what is not covered by proofs.
- `shell/`: Rust program that calls the Lean core. `src/core.rs` wraps the
  core, `src/store.rs` is the SQLite database, `src/gui.rs` is the window,
  `src/cli.rs` is the command-line interface.

## Check the proofs

    lake build

A proof with a gap does not build. To see what a theorem rests on:

    echo 'import ProvedPayments
    #print axioms ProvedPayments.forecast_step' > /tmp/Check.lean
    lake env lean /tmp/Check.lean

## Build and use

    lake build ProvedPayments:static
    cd shell
    cargo test
    cargo build

The program is then `shell/target/debug/proved_payments_shell`. Called `pp`
below. Without a command it opens the window:

    pp

The window has pages for the dashboard, contracts, due payments, actual
payments and the forecast, and a button to back up the database. Unlike the
prototype it has no SQL console and no script editor: every change goes
through the proved core, so the window cannot store inconsistent data.

The same actions are available as commands:

    pp balance 1000.00
    pp contract Rent
    pp contract Salary
    pp due 1 -500.00 2027-01-10 January
    pp due 2 2500.00 2027-01-27
    pp forecast 2027-01-10 2027-01-27
    pp pay 1 -700.00 2027-01-08 "bank transfer"
    pp dues
    pp payments

Data is kept in `proved_payments.db` in the current directory, or in the file
given with `--db FILE`. Amounts are stored as whole cents and dates as day
numbers. Database files are ignored by git, so personal data is not committed.

The shell links the Lean runtime from the local Lean toolchain, so it only
runs on a machine with Lean installed. A self-contained binary is future work.

## Workflow for a new feature

1. Write the request in plain language.
2. Add it to `REQUIREMENTS.md` with a worked example and get sign-off.
3. State it as a Lean theorem.
4. Implement in Lean and prove the theorem.
5. Expose it in `Ffi.lean` and use it from the shell.
