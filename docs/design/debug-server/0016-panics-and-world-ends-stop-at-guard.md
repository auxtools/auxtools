# Stopping panics and world shutdowns at `guard`

A Rust panic unwinding across BYOND's `extern "C"` call into the debug server aborts DreamDaemon. DM
code run by the server can also shut down or reboot the world, dropping the server while outer Rust
frames still hold their reference, and during an in-place reboot the next world is already loaded
with its own procs before the call returns. BYOND entry points that do server work therefore run
inside `guard`, which stops both panics and `WorldEnded` unwinds before they cross the FFI boundary.

- After three consecutive panics (`LOST`), or a panic during recovery itself, the debugger gives up:
  it removes all breakpoints, stops handling instructions, ends any active step and forgets
  stepped-over breakpoints (see
  [a breakpoint opcode never reaches BYOND](0003-a-breakpoint-opcode-never-reaches-byond.md)), tells
  clients why and refuses them, and leaves the world running without a debugger. Any call that
  returns normally resets the panic count.
- Panic recovery and giving up run while the server is still held. When a panic happens while an
  outer frame already holds the server, giving up is deferred until that frame finishes (see
  [holding and lending the debug server](0053-holding-and-lending-the-debug-server.md)).
- When an evaluation's DM call ends the world (detected through `WORLD_ENDS`), it skips restoring
  `try` handlers and the stub's locals table because those IDs and frames belong to the ended world,
  leaks the returned value and its arguments, forgets (does not release) the run's string
  references, and unwinds with `WorldEnded` without touching the dropped server. `guard` catches
  `WorldEnded` without counting it as a panic. Other paths read `WORLD_ENDS` too (a reload's
  initializer call, `guard_server`, and `on_server`), but only an evaluation's call unwinds with
  `WorldEnded`.

## Applies to

- `debug_server/src/lib.rs`: `WorldEnded`, `WORLD_ENDS`, `LOST`, `guard`, `guard_server`, `settle`,
  `give_up`, `GIVING_UP`
- `debug_server/src/server.rs`: `Server::recover_from_panic`
- `debug_server/src/server/eval.rs`: `call_with_locals`, `Evaluation::run_stub`,
  `compile_and_run_expr`
- `debug_server/src/assemble_env.rs`: `CodeStrings::forget`
