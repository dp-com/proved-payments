#!/bin/sh
# Builds the program for Windows: dist/proved-payments-windows-x86_64.zip
#
# Run in Git Bash on Windows, with Lean (elan) and Rust (MSVC) installed.
#
# Lean for Windows is built with its own C compiler, which does not mix with
# the one Rust uses there. So the proved core, with the Lean runtime inside
# it, becomes one file, pp_core.dll, built with Lean's compiler; the program
# loads it at start.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

lake build ProvedPayments ProvedPayments:static

P=$(lean --print-prefix | tr '\\' '/')
core=$(find .lake/build/lib -maxdepth 1 -name '*ProvedPayments*.a' | head -n 1)
[ -n "$core" ] || { ls -R .lake/build/lib | head -n 40; echo "core library not found"; exit 1; }
mkdir -p dist/windows
leanc -c -O2 shell/shim.c -o dist/windows/shim.o
"$P/bin/clang.exe" --sysroot "$P" -fuse-ld=lld -shared \
  -o dist/windows/pp_core.dll \
  dist/windows/shim.o \
  -Wl,--export-all-symbols -Wl,-u,_tls_used \
  -Wl,--whole-archive "$core" -Wl,--no-whole-archive \
  -L "$P/lib" -L "$P/lib/lean" \
  -Wl,--start-group -lInit -lleanrt -Wl,--end-group \
  -Wl,-Bstatic -lc++ -lc++abi -lgmp -luv -lunwind -lpthread -Wl,-Bdynamic \
  -lpsapi -luser32 -ladvapi32 -liphlpapi -luserenv -lws2_32 -ldbghelp -lole32 -lshell32 \
  -licu -lucrtbase -lbcrypt -lm -Wl,--gc-sections

# Tests and the program need the core beside them or on PATH.
rm dist/windows/shim.o
[ -z "${PP_CORE_ONLY:-}" ] || exit 0
export PATH="$root/dist/windows:$PATH"
(cd shell && cargo test --release && cargo build --release)
cp shell/target/release/proved_payments_shell.exe dist/windows/proved-payments.exe
cp LICENSE THIRD-PARTY.md dist/windows/
echo "Built dist/windows"
