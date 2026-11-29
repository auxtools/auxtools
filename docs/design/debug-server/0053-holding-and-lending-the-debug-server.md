# Holding and lending the debug server

At most one live `&mut Server` may exist at a time. BYOND enters `DEBUG_SERVER` through the
instruction hook, runtime error handler, launcher proc hooks, Windows crash handler, and panic
recovery in `guard`, and while handling an entry the server often runs DM code of its own
(evaluations, conditions, assembly, reloads, hover reads, writes, or a datum's `Del()` when dropping
its last reference, such as when a pause ends). Taking a second `&mut Server` from `DEBUG_SERVER`
inside that DM breaks Rust's aliasing rules: the compiler may assume fields written only through the
inner reference (such as whether code went to the background or the evaluation's runtime error) did
not change across the call. Re-entering the hook's normal path outside evaluations could also let a
breakpoint or runtime error in server-run DM pause again (a nested pause during `Del()` while
dropping the paused state would replace the state being dropped), or start a request inside another
(a pause request entering a nested pause loop while waiting for an evaluation).

## Holding the server

`SERVER_HELD` is an `AtomicBool` with no thread-local storage, set across every `guard_server` call
(including nested ones). The outermost `guard_server` clears it only after `settle` and any pending
give-up: dropping the pause state during recovery can run a datum's `Del()`, and clearing the flag
while `guard_server` still holds its reference would let the hook take a second one and pause again.
`DebugServerInstructionHook` stores no `Server` reference, takes it only when not held, and runs no
DM on its fast path.

`free_server` returns nothing while held, so `on_server` and `guard` never take a second reference.
A panic caught while held is counted without recovering the outer frame's server. On the third
consecutive panic (see
[stopping panics and world shutdowns at `guard`](0016-panics-and-world-ends-stop-at-guard.md)),
`settle` removes all breakpoints at once and stores the reason in `GIVING_UP` because
`Stepper::stop` and `Server::give_up` need the server. The outermost `guard_server` then finishes
`give_up` on its server unless the world ended meanwhile.

`Stepper` lives on `Server`, reached through the `&mut Server` the hook already has, rather than in
a `thread_local!` (a lookup on every instruction on BYOND's thread, calling `__tls_get_addr` in a
Linux `.so`) or a `static mut` (nothing ties it to BYOND's thread). State that callbacks write while
held lives in statics outside `Server`: `EVAL_RAN`, `EVAL_ERRORS`, `STEPPED_OVER_WHILE_HELD`, and
`GIVING_UP` (last frame, evaluation errors, breakpoints stepped over while held, and pending
give-up). The evaluation statics are cleared before DM runs and read after BYOND returns.

## Callbacks and requests while held

Before running its own DM, the server calls `hear_all` so the held path sees every instruction even
when the fast path narrowed the hook to a few opcodes. While held, the hook avoids `Server`: it
feeds coverage and the profiler (as evaluation time), records the running frame so an evaluation can
tell whether its code went to the background, and steps over breakpoints into
`STEPPED_OVER_WHILE_HELD`, re-arming them at the next instruction seen while held and when the
outermost `guard_server` ends (by then BYOND has run the instruction) and forgetting them when all
breakpoints are removed. It handles no requests, takes no step actions, and never pauses, so a pause
cannot interrupt a long-running evaluation.

While held, `handle_runtime` records the error for the evaluation (unless a `try` above the
expression catches it) and never pauses, because pausing on a runtime error inside an evaluation
would require nested pauses. Because holding the server is the only condition, these paths cover
every DM run while held with no flag. Setup waiting for the debugger (`process_until_configured`)
also runs inside `guard_server`, so an evaluation run before the server is installed still records
its runtime error instead of reporting that the code slept.

`Server::process` handles every pending request in one pass and pauses afterward if any asked to,
combining the flag with `|=` rather than `||` so short-circuiting does not dequeue and drop every
request after the first that asked for a pause.

## Lending and world end

Only an evaluation's call into its stub (`compile_and_run_expr`) lends the server across the call
into BYOND, because launcher hooks must reach `Server` when that DM ends or reboots the world
(`world.Del()`, `world.Reboot()`) to notify and disconnect clients, wait for a coverage report
before a reboot, or note that the world continues after a failed `world/Del()`. While held,
`on_server` uses `SERVER_LENT` if present: deriving the inner reference from the innermost live one
satisfies Rust's aliasing rules, whereas taking a second from `DEBUG_SERVER` does not. While held
and not lent, `on_server` does nothing, so launcher hooks and the crash handler do nothing from
other server-run DM (reloads, reads, writes, assembly, dropping values, and `Server::evaluating`
paths such as skin and script reloads, reconnects, and console commands).

`debugger_shutdown` clears `SERVER_HELD`, `SERVER_LENT`, and `GIVING_UP` before dropping the server
so the next world's server is not treated as held or lent and a pending give-up for one world is
never finished on the next (see
[stopping panics and world shutdowns at `guard`](0016-panics-and-world-ends-stop-at-guard.md) for
`WORLD_ENDS`).

## Applies to

- `debug_server/src/lib.rs`: `DEBUG_SERVER`, `SERVER_HELD`, `SERVER_LENT`, `server_held`,
  `free_server`, `guard`, `guard_server`, `settle`, `give_up`, `GIVING_UP`, `on_server`, `lend`,
  `debugger_shutdown`, `DebugServerInstructionHook`, `attend`, `overhear`, `install_server`
- `debug_server/src/instruction_hooking.rs`: `Stepper`, `handle_runtime`, `passes`,
  `Server::handle_instruction`, `STEPPED_OVER_WHILE_HELD`, `runs_while_held`,
  `rearm_stepped_over_while_held`, `unhook_all`
- `auxtools/src/instruction_hook.rs`: `hear_all`
- `debug_server/src/server.rs`: `Server::process`, `Server::handle_request`, `Server::stepping`
- `debug_server/src/server/eval.rs`: `Evaluation`, `EVAL_RAN`, `EVAL_ERRORS`, `Evaluation::runs`,
  `Evaluation::ran`, `Evaluation::begin`, `Evaluation::forget_error`, `Evaluation::take_error`,
  `Evaluation::runtime`, `Evaluation::callee_notes`, `compile_and_run_expr`, `eval_expr_plain`,
  `Server::evaluating`, `Server::lend`
- `debug_server/src/server/reading.rs`: `read_expr`
- `debug_server/src/server/reload.rs`: `apply_hot_reload`
- `debug_server/src/launched.rs`: `start`, `world_new`, `world_del`, `world_reboot_declined`,
  `spawn_inbox`, `spawn_next`, `spawn_done`
- `debug_server/src/crash_handler_windows.rs`: `exception_filter`
