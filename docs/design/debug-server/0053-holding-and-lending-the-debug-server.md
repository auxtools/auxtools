# Holding and lending the debug server

At most one live `&mut Server` may exist at a time. The debug server lives in the private static
`DEBUG_SERVER`, and BYOND enters it from several callbacks: the instruction hook
(`DebugServerInstructionHook`), the runtime error handler (`handle_runtime`), the launcher's helper
proc hooks (`world/New`, `world/Del`, a declined reboot, and the three spawn hooks) and the Windows
crash handler (both routed through `on_server`), and `guard` during panic recovery. While handling
any of these entries, the server often runs DM code of its own, including evaluations, breakpoint
and watch conditions, assembly (which calls procs such as `text2path()`), data breakpoint checks,
hover reads, variable writes, hot reloads, skin and client script reloads, reconnects, and a datum's
`Del()` when the server drops the last reference to it (for example when a pause ends and the paused
state is dropped).

BYOND calls back into those entry points from inside that DM code. Taking a second `&mut Server`
from `DEBUG_SERVER` while an outer `&mut Server` is still live violates Rust's aliasing rules: the
compiler may assume that fields written only through the inner reference (such as whether evaluated
code went to the background, or the evaluation's runtime error) did not change across the call into
BYOND. Outside evaluations, re-entering the instruction hook's normal path could also let a
breakpoint or runtime error inside the server's own DM code pause the world again (for instance, a
nested pause during a `Del()` triggered while dropping the paused state would replace the paused
state being dropped). To uphold the single-reference invariant, the debug server tracks when it is
held, keeps callback-written state outside `Server`, and explicitly lends its active `&mut Server`
across calls that must still reach `on_server`.

## Holding the server

`SERVER_HELD` is an `AtomicBool` static (with no thread-local storage) set whenever code holds the
server through `guard_server`. That covers the instruction hook's slow path (`attend`), `on_server`,
and the server of a world waiting for its debugger before installation (`start` in `launched.rs`).
Nested `guard_server` calls leave `SERVER_HELD` set. When the outermost `guard_server` finishes its
work, it calls `settle` and finishes any pending give-up before clearing `SERVER_HELD`, so panic
recovery (`Server::recover_from_panic`) and giving up run while the server is still held. The server
must stay held during recovery because dropping the pause state can run a datum's `Del()`. If
`SERVER_HELD` were already clear while `guard_server` still held its `&mut Server`, the instruction
hook would take a second `&mut Server` and could trigger a nested pause.

`on_server` and `guard` obtain `&mut Server` from `DEBUG_SERVER` through `free_server`, which
returns `None` while `server_held` reports that the server is held. When `guard` catches a panic
while the server is held (for example in `overhear` or the held runtime error handler), `settle`
still counts the panic without attempting to recover a server held by an outer frame. If that panic
is the third consecutive panic (`LOST`), `settle` removes all breakpoints (`unhook_all`) and stores
the give-up message in `GIVING_UP`, because `Stepper::stop` and `Server::give_up` require the
server. When the outermost `guard_server` finishes its work, it takes any pending message from
`GIVING_UP` and calls `give_up` (`Stepper::stop`, then `Server::give_up`) on its server unless the
world ended during that work (see
[stopping panics and world shutdowns at `guard`](0016-panics-and-world-ends-stop-at-guard.md)).
When `settle` already has the server, it calls `give_up` directly.

`DebugServerInstructionHook` stores no reference to `Server`. It checks `server_held` itself and
takes the server from `DEBUG_SERVER` only when it is not held, and nothing on its fast path
(`passes`, `rest`) runs DM code. At a world end, `debugger_shutdown` takes the server whether or not
it is held (covered in the last section below).

## Callbacks while the server is held

When BYOND invokes the instruction hook while `SERVER_HELD` is set, the hook avoids `Server`
altogether:

- The instruction hook itself feeds line coverage before calling `overhear`.
- `overhear` makes the hook hear every instruction, feeds the profiler as evaluation time, and
  delegates to `runs_while_held`.
- `runs_while_held` records the currently running frame via `Evaluation::runs`, which an evaluation
  reads after BYOND returns to determine whether the evaluated code went to the background.
- `runs_while_held` also steps over any breakpoint instruction by copying its original words back
  and recording it in `STEPPED_OVER_WHILE_HELD`. Those breakpoints are re-armed by
  `rearm_stepped_over_while_held` at the next instruction the hook sees while the server is held
  and when the outermost `guard_server` ends (by then BYOND has executed the instruction), and
  `unhook_all` forgets the list. The normal path's stepped-over list remains on `Server`, as
  described in
  [storing stepper state on the debug server](0051-the-stepper-state-belongs-to-the-debug-server.md).
- This path handles no client requests, takes no step actions, and never pauses (see
  [blocking client requests while the debugger runs DM](0010-no-requests-are-handled-while-the-debugger-runs-dm.md)).

When BYOND invokes `handle_runtime` while `SERVER_HELD` is set, it records the error via
`Evaluation::runtime` (unless a `try` above the expression catches it) and never pauses. Pausing on
a runtime error inside an evaluation is not supported because it would require nested pauses.

Because holding the server is the single condition for these paths, they cover every DM run while
the server is held rather than only expression evaluations, and code that runs DM does not set any
flag. Because `process_until_configured` also runs inside `guard_server`, an evaluation run while a
world waits for its debugger (before `install_server` installs the server into `DEBUG_SERVER`) still
records its runtime error instead of reporting that the code slept.

## State written outside `Server`

The state that BYOND's callbacks write while the server is held lives in statics outside `Server`:

- `EVAL_RAN` (an `AtomicPtr` in `debug_server/src/server/eval.rs`) holds the frame that last ran,
  written by `Evaluation::runs` and read by `Evaluation::ran`.
- `EVAL_ERRORS` (a `Mutex` in `debug_server/src/server/eval.rs`) holds the evaluation's runtime
  error, runtime errors raised by procs it called, and a count of how many additional errors
  occurred, written by `Evaluation::runtime` and read by `Evaluation::take_error` and
  `Evaluation::callee_notes`.
- `STEPPED_OVER_WHILE_HELD` (in `debug_server/src/instruction_hooking.rs`) holds breakpoints stepped
  over while the server is held.
- `GIVING_UP` (a `Mutex` holding an optional message in `debug_server/src/lib.rs`) stores the reason
  for a pending give-up recorded by `settle` when a third consecutive panic happens while the server
  is held, which the outermost `guard_server` takes and finishes through `give_up`.

`Evaluation::begin` and `Evaluation::forget_error` clear the evaluation statics before running DM,
and the code that ran DM reads them after BYOND returns. `Evaluation` on `Server` now holds only the
compiled-code cache.

## Lending the server

Some DM calls initiated by the server still need launcher hooks to reach `Server`. The launcher
stops and reboots a world by evaluating `world.Del()` or `world.Reboot()`, and the `world/Del` hook
uses `&mut Server` to notify clients of shutdown and disconnect them (`world_shutting_down`), wait
for a coverage report before a reboot (`world_may_end`), or note that the world continues after a
failed `world/Del()`.

Only an evaluation's call to its stub (`compile_and_run_expr`) lends the server across the call into
BYOND, through `Server::lend` and `lend`. `lend` stores a raw pointer derived from the caller's
`&mut Server` in `SERVER_LENT`, runs the call, and restores the previous value on return or unwind.
Rust's borrow checker prevents the caller from using its `&mut Server` while `lend` is active.

When `on_server` runs while `SERVER_HELD` is set, it takes the lent pointer from `SERVER_LENT` if
one is present, clears `SERVER_LENT` while using it, and restores it afterward unless the world
ended meanwhile. Deriving the inner `&mut Server` from the innermost live reference satisfies Rust's
aliasing rules, whereas taking a second reference from `DEBUG_SERVER` does not. While the server is
held and not lent, `on_server` does nothing and returns `None`, so any launcher hook or the Windows
crash handler reached from those paths does nothing. That covers `Server::evaluating` (used by skin
and client script reloads, reconnects, the `#skin` and `#script` console commands, and the in-list
values command), where no launcher hook is expected to run, as well as hot reloads, data breakpoint
checks, reads, variable writes, assembly, and dropping values.

## What remains at a world end

`debugger_shutdown` clears `SERVER_HELD`, `SERVER_LENT`, and `GIVING_UP` before dropping the server
so the next world's server is not treated as held and a give-up left pending for one world's server
is never finished on the next. During an in-place reboot, the next world loads before the
evaluation's call into BYOND returns.

When DM run by the server ends or reboots the world (such as evaluating `world.Del()` or
`world.Reboot()`), `debugger_shutdown` still drops the server while outer Rust frames hold their
reference to it. An evaluation checks `WORLD_ENDS` after its call and unwinds with `WorldEnded`
without touching the dropped server (see
[stopping panics and world shutdowns at `guard`](0016-panics-and-world-ends-stop-at-guard.md)). Code
that runs DM outside an evaluation call does not check `WORLD_ENDS`.

## Applies to

- `debug_server/src/lib.rs`: `DEBUG_SERVER`, `SERVER_HELD`, `SERVER_LENT`, `server_held`,
  `free_server`, `guard`, `guard_server`, `settle`, `give_up`, `GIVING_UP`, `on_server`, `lend`,
  `debugger_shutdown`, `DebugServerInstructionHook`, `attend`, `overhear`, `install_server`
- `debug_server/src/instruction_hooking.rs`: `handle_runtime`, `passes`,
  `Server::handle_instruction`, `STEPPED_OVER_WHILE_HELD`, `runs_while_held`,
  `rearm_stepped_over_while_held`, `unhook_all`
- `debug_server/src/server/eval.rs`: `Evaluation`, `EVAL_RAN`, `EVAL_ERRORS`, `Evaluation::runs`,
  `Evaluation::ran`, `Evaluation::begin`, `Evaluation::forget_error`, `Evaluation::take_error`,
  `Evaluation::runtime`, `Evaluation::callee_notes`, `compile_and_run_expr`, `Server::evaluating`,
  `Server::lend`
- `debug_server/src/launched.rs`: `start`, `world_new`, `world_del`, `world_reboot_declined`,
  `spawn_inbox`, `spawn_next`, `spawn_done`
- `debug_server/src/crash_handler_windows.rs`: `exception_filter`
