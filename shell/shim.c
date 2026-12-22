/* Reference counting for Lean objects. Lean defines these as inline C
   functions, so Rust reaches them through this file. */
#include <lean/lean.h>

void pp_shim_inc(lean_object *o) { lean_inc(o); }
void pp_shim_dec(lean_object *o) { lean_dec(o); }
