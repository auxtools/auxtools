# Data breakpoint lifetimes and detecting DM throws

Data breakpoints monitor a pointer target or a frame slot (a local variable, an argument, or `.`)
and are checked before each instruction while active. BYOND's behavior around deleted targets,
unwinding, and `throw` determines which targets are accepted and when data breakpoints end.

- **Deleted targets:** Reading a pointer whose target was deleted raises a runtime error. Because
  `watched_changes` reads pointers inside the instruction hook while the debug server is held,
  `handle_runtime` sends a runtime error raised while `server_held()` to `Evaluation::runtime`
  instead of triggering the world's runtime error breakpoints. `watched_changes` drops the recorded
  error with `Evaluation::forget_error`. The data breakpoint ends because the target can no longer
  be read ("target no longer exists").
- **Detecting `throw`:** BYOND does not pass a DM `throw` through the runtime error hook. The
  instruction hook therefore always hears the `throw` opcode, even while resting, reports thrown
  errors itself, and marks the frames that start unwinding.
- **Unwound frames:** Frames unwound by a runtime error or `throw` run neither `Ret` nor `End`, and
  `world/Error` runs above the frame of an uncaught error so unwound frames still look live while
  it runs. `note_unwinding` records frames from the current one outward when a runtime error or
  `throw` starts, and `end_unwound_watches` ends their data breakpoints only once execution runs in
  a frame the exception left or in another stack, and only for frames that are neither live nor
  asleep then.
- **Returning frames:** `end_returning_watches` ends a frame's data breakpoints on return, but only
  after any stop on its `Ret` or `End`, so a stop there still shows them and a data breakpoint
  added during that stop ends on return too.
- **Target validation:** A pointer to an evaluated expression's own variables expires when the
  evaluation returns, so `pointer_to` accepts only a pointer that names something and can still be
  read after that evaluation returns.

## Applies to

- `debug_server/src/server/watches.rs`: `watched_changes`, `note_unwinding`, `end_unwound_watches`,
  `end_returning_watches`, `pointer_to`
- `debug_server/src/instruction_hooking.rs`: `OPCODE_THROW` branch of `Server::handle_instruction`,
  `rest`, `handle_runtime`
- `debug_server/src/server/eval.rs`: `Evaluation::runtime`, `Evaluation::forget_error`
- `debug_server/src/lib.rs`: `server_held`
