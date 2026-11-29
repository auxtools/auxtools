# Storing stepper state on the debug server

The debugger keeps per-server stepping state in a `Stepper` stored in `Server::stepping`, holding
the current step action, the last frame and opcode, when a pause was requested, and the
`stepped_over` list of breakpoints waiting to be re-armed. On its normal path, the instruction hook
accesses it through the `&mut Server` it already receives. Keeping this state on `Server` avoids
both a `thread_local!`, which would add a thread-local lookup on every instruction on BYOND's thread
(calling `__tls_get_addr` in a Linux `.so`), and a `static mut`, which nothing ties to BYOND's
thread.

Three stepping-related globals remain outside `Server` on purpose:

- `ORIGINAL_BYTECODE` records the original instruction words replaced by each breakpoint, which
  describe BYOND's bytecode rather than the state of one debug server.
- `LAST_MARK` is the process-wide atomic counter that numbers frame marks. Marks are written into
  BYOND's proc instance memory (the `mega_hack` field), which BYOND neither initializes nor stops
  reusing and which outlives a debug server (see
  [marking the stepped frame in its proc instance](0002-mark-the-stepped-frame-in-the-proc-instance.md)).
  Because a new debug server is created at each world load, including an in-place reboot, restarting
  the counter at `0x8001` per server could hand out a mark that a long-sleeping proc instance still
  carries from the previous server. That collision would keep the step from ending and cause the
  debugger to pause later in an unrelated proc.
- `STEPPED_OVER_WHILE_HELD` in `debug_server/src/instruction_hooking.rs` holds breakpoints stepped
  over by `runs_while_held` while the server is held, when the instruction hook cannot touch
  `Server` (see
  [holding and lending the debug server](0053-holding-and-lending-the-debug-server.md)).
  `rearm_stepped_over_while_held` re-arms those breakpoints at the next instruction the hook sees
  while the server is held and when the outermost `guard_server` ends, and `unhook_all` forgets the
  list.

The stepper state is dropped with `Server` at shutdown. Because `unhook_all` cannot reach the
server's state, it does not stop a step or clear `stepped_over`, though it forgets
`STEPPED_OVER_WHILE_HELD`. Instead, `Stepper::stop` ends the step action and empties `stepped_over`,
and is called in two places: when the last client disconnects (in `remove_client`, after clearing
breakpoints) and when the debugger gives up after repeated panics (in `give_up` in `lib.rs`, called
by `settle` when it has the server or by the outermost `guard_server` when `settle` left a give-up
pending while the server was held). Without calling `Stepper::stop` on the give-up path, a non-empty
`stepped_over` list left behind after a panic would keep the instruction hook's fast path (`passes`)
from ever passing again for the rest of the world.

## Applies to

- `debug_server/src/instruction_hooking.rs`: `Stepper`, `Stepper::stop`, `LAST_MARK`,
  `ORIGINAL_BYTECODE`, `STEPPED_OVER_WHILE_HELD`, `runs_while_held`,
  `rearm_stepped_over_while_held`, `unhook_all`, `passes`
- `debug_server/src/server.rs`: `Server::stepping`
- `debug_server/src/server/sessions.rs`: `remove_client`
- `debug_server/src/lib.rs`: `settle`, `give_up`, `guard_server`
