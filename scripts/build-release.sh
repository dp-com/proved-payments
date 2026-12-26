#!/bin/sh
# Builds the program for distribution on Linux or macOS, for example
# dist/proved-payments-linux-x86_64. For Windows see build-windows.sh.
#
# The result needs no Lean installation. On Linux it needs a C library at
# least as new as the one on the machine that built it.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

lake build ProvedPayments ProvedPayments:static

# Keep the builder's home directory and user name out of the program.
toolchain=$(lean --print-prefix)
export RUSTFLAGS="--remap-path-prefix=$toolchain=/lean --remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$root=/src"
export CFLAGS="-ffile-prefix-map=$HOME/.cargo=/cargo -ffile-prefix-map=$root=/src"
(cd shell && cargo build --release --target-dir target/dist)

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) name=proved-payments-linux-x86_64 ;;
  Darwin-arm64) name=proved-payments-macos-arm64 ;;
  Darwin-x86_64) name=proved-payments-macos-x86_64 ;;
  *) name=proved-payments-$(uname -s)-$(uname -m) ;;
esac
mkdir -p dist
cp shell/target/dist/release/proved_payments_shell "dist/$name"
echo "Built dist/$name"
