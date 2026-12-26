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
- `ProvedPayments/Change.lean`: changing and removing due payments.
- `ProvedPayments/Undo.lean`: the parts of a payment and undoing a payment.
- `ProvedPayments/Recurring.lean`: entering many due payments on a schedule.
- `ProvedPayments/Ffi.lean`: the functions the shell calls. No logic.
- `REQUIREMENTS.md`: the requirements in plain language, each linked to its
  theorem, and what is not covered by proofs.
- `shell/`: Rust program that calls the Lean core. `src/core.rs` wraps the
  core, `src/store.rs` is the SQLite database, `src/gui.rs` is the window,
  `src/import.rs` reads a database of the earlier app,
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
    pp due edit 2 2600.00 2027-01-28
    pp due delete 2
    pp due repeat 1 -500.00 2027-01-31 12 month "Rent 2027"
    pp contract rename 1 "Flat rent"
    pp pay edit 1 1 -500.00 2027-01-08 "corrected"
    pp pay undo 1

Data is kept in `proved_payments.db` in the current directory, or in the file
given with `--db FILE`. Amounts are stored as whole cents and dates as day
numbers. Database files are ignored by git, so personal data is not committed.

### Import from the earlier app

    pp import OLD.db                 # shows what the file holds, changes nothing
    pp import OLD.db in out in in    # one direction per contract, in the order shown

The earlier app did not record whether a payment was money in or money out,
so a direction is given for each contract. Import works only into an empty
database, never changes the old file, and does not touch the balance: set
today's real balance afterwards. Imported actual payments are kept as
history and cannot be undone. In the window: "Import from earlier app…".

## Build for distribution

    scripts/build-release.sh     # Linux and macOS
    scripts/build-windows.sh     # Windows, in Git Bash

Each writes one program file to `dist/`, for the system it runs on. The file
runs without Lean installed: the Lean runtime is linked into it. The scripts
keep the builder's user name and folders out of the Linux and macOS files.

| System | File | Needs |
|---|---|---|
| Linux, x86-64 | `proved-payments-linux-x86_64` | A desktop whose C library is at least as new as the builder's (glibc 2.39 for the published file). |
| Windows, x86-64 | `proved-payments-windows-x86_64.exe` | Windows 10 version 1903 or newer. |
| macOS, Apple silicon | `proved-payments-macos-arm64` | A macOS at least as new as the builder's. |
| macOS, Intel | `proved-payments-macos-x86_64` | A macOS at least as new as the builder's. |

On Windows the program is built for Rust's `x86_64-pc-windows-gnullvm`
target with the CLANG64 tools of MSYS2, because that is the compiler family
Lean itself uses there and Lean's runtime has to be part of the program
file. The script's header lists what to install.

`.github/workflows/build.yml` runs these builds and all tests on GitHub's
machines for the four systems and keeps the program files.

The files contain the Lean runtime (Apache 2.0), GMP (LGPL), libuv (MIT),
LLVM's libc++ (Apache 2.0 with LLVM exception), SQLite (public domain) and
the Rust crates listed in `shell/Cargo.lock`. Their licence terms apply when
a file is given to others; see `THIRD-PARTY.md`.

## Workflow for a new feature

1. Write the request in plain language.
2. Add it to `REQUIREMENTS.md` with a worked example and get sign-off.
3. State it as a Lean theorem.
4. Implement in Lean and prove the theorem.
5. Expose it in `Ffi.lean` and use it from the shell.

## Licence

Copyright 2026 Proved Software. Licensed under the Apache License, Version
2.0; see `LICENSE`. Third-party software in the program file is listed in
`THIRD-PARTY.md`.

The proofs cover what `REQUIREMENTS.md` says they cover, and that file also
lists what they do not cover. The software comes without warranty, as the
licence states.
