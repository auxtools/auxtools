# Stopping panics and world shutdowns at `guard`

BYOND calls into the debug server through `extern "C"` functions, and a Rust panic unwinding into
BYOND's caller aborts DreamDaemon. DM code run by the server can also shut down or reboot the world,
dropping the server while outer Rust frames still hold their reference to it (see
[holding and lending the debug server](0053-holding-and-lending-the-debug-server.md)). By the time
the call returns, the next world already has its own procs. Every entry point from BYOND therefore
runs inside `guard`, which stops both panics and world-end unwinds before they cross the FFI
boundary.

- `guard_server` runs `settle` before releasing the server, so panic recovery and giving up run
  while the server is still held, ensuring any `Del()` triggered when `Server::recover_from_panic`
  drops the pause state cannot take a second `&mut Server`. When `guard` catches a panic without a
  server reference, it recovers the server only if the server is not held (`free_server`). A panic
  caught while the server is held is still counted without recovering a server held by an outer
  frame. When recovery runs, `Server::recover_from_panic` drops connected clients, clears the pause
  state, and stops the profiler and coverage.
- After three consecutive panics (`LOST`), or a panic during recovery itself, the debugger gives up:
  it removes all breakpoints (`unhook_all`), stops handling instructions, ends any active step and
  forgets stepped-over breakpoints (`Stepper::stop`), tells connected clients why and refuses them
  (`Server::give_up`), and leaves the world running without a debugger. When `settle` has the
  server, it calls `give_up` directly to run `Stepper::stop` and `Server::give_up`. When the third
  panic happens while the server is held and `settle` has no server, `settle` still runs
  `unhook_all` and stores the message in `GIVING_UP`, and the outermost `guard_server` takes it when
  its work ends and calls `give_up` on its server unless the world ended during that work. Any call
  that returns normally resets the panic count.
- An evaluation tracks the world-end counter (`WORLD_ENDS`) across its DM call. If the counter
  changed, `call_with_locals` skips restoring `try` handlers and the stub's locals table because
  those IDs and frames belong to the ended world. When `Evaluation::run_stub` finds that
  `WORLD_ENDS` changed across the call, it leaks the returned value, forgets the run's string
  references (`CodeStrings::forget`), and returns `StubRun::WorldEnded`. `compile_and_run_expr`
  then leaks its arguments and unwinds with the `WorldEnded` payload.
- `guard` catches a `WorldEnded` unwind before it reaches code that would touch the destroyed
  server, reports "the world shut down", and does not count it as a panic.

## Applies to

- `debug_server/src/lib.rs`: `WorldEnded`, `WORLD_ENDS`, `LOST`, `guard`, `guard_server`,
  `free_server`, `settle`, `give_up`, `GIVING_UP`
- `debug_server/src/server.rs`: `Server::recover_from_panic`
- `debug_server/src/server/eval.rs`: `call_with_locals`, `Evaluation::run_stub`, `compile_and_run_expr`
- `debug_server/src/assemble_env.rs`: `CodeStrings::forget`
