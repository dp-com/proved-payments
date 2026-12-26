#!/bin/sh
# Builds the program for Windows: dist/proved-payments-windows-x86_64.exe
#
# Run in Git Bash on Windows with Lean (elan) and Rust installed, plus the
# CLANG64 tools of MSYS2 (clang, lld, libc++, libunwind) in C:\msys64.
#
# Lean for Windows is built with the LLVM flavour of MinGW, and its runtime
# must be part of the program file itself. So the program is built for
# Rust's matching target, x86_64-pc-windows-gnullvm, not the usual MSVC one.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

lake build ProvedPayments ProvedPayments:static

target=x86_64-pc-windows-gnullvm
rustup target add $target
export PATH="/c/msys64/clang64/bin:$PATH"
export CC=clang AR=llvm-ar
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=clang
# Link the unwinding library into the program instead of needing its DLL.
export RUSTFLAGS="-C target-feature=+crt-static"

(cd shell && cargo test --release --target $target && cargo build --release --target $target)
mkdir -p dist
cp shell/target/$target/release/proved_payments_shell.exe dist/proved-payments-windows-x86_64.exe
echo "Built dist/proved-payments-windows-x86_64.exe"
