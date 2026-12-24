#!/bin/sh
# Builds the program for distribution: dist/proved-payments-linux-x86_64
#
# The result needs no Lean installation. It does need a Linux desktop with a
# C library at least as new as the one on the machine that built it.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

lake build ProvedPayments ProvedPayments:static

# Keep the builder's home directory and user name out of the program.
toolchain=$(lean --print-prefix)
export RUSTFLAGS="--remap-path-prefix=$toolchain=/lean --remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$root=/src"
export CFLAGS="-ffile-prefix-map=$HOME/.cargo=/cargo -ffile-prefix-map=$root=/src"
(cd shell && cargo build --release --target-dir target/dist)

mkdir -p dist
cp shell/target/dist/release/proved_payments_shell dist/proved-payments-linux-x86_64
echo "Built dist/proved-payments-linux-x86_64"
