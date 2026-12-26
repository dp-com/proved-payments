/* The few things the shell needs from Lean's C side.

   Reference counting: Lean defines it as inline C functions, so Rust reaches
   it through this file. Start-up: the Lean runtime and the core are
   initialised here, so the shell needs no symbol of the Lean runtime. */
#include <lean/lean.h>

void lean_initialize_runtime_module(void);
void lean_initialize_thread(void);
lean_object *initialize_ProvedPayments_ProvedPayments(uint8_t builtin);

void pp_shim_init(void) {
  lean_initialize_runtime_module();
  lean_dec_ref(initialize_ProvedPayments_ProvedPayments(1));
  lean_io_mark_end_initialization();
}

/* For a thread other than the one that called pp_shim_init, before its
   first use of the core. */
void pp_shim_thread_init(void) { lean_initialize_thread(); }

void pp_shim_inc(lean_object *o) { lean_inc(o); }
void pp_shim_dec(lean_object *o) { lean_dec(o); }
