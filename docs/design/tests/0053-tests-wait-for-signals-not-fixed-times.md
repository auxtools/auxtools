# Waiting for signals instead of fixed sleeps in tests

Tests that sleep for a fixed duration or check a timing guess depend on machine load and can either
flake or pass without exercising the condition under test. When the test world, the launcher, or the
debug adapter can expose an observable signal that the target state has been reached, tests
synchronize on that signal instead.

## Pausing an idle world

The `dap_test` check "pause idle world" (in the `pausing` group) sets the test world's `idle_ticks`
to `30` so that `main_loop` logs `dap: idling` and sleeps for three seconds. A pause request sent
while the world is idle must land in the debugger's own helper loop, which the check observes as a
single stack frame marked subtle with no source.

Waiting for `dap: idling` alone is not sufficient. The debug server handles requests before any DM
instruction, including the instructions `main_loop` executes between logging `dap: idling` and
calling `sleep`. A pause request processed in that window pauses `main_loop` itself rather than the
helper loop.

To avoid guessing from tick duration or adding a dedicated idle signal to the debugger, `main_loop`
stores `world.time` in the global `idle_from` before logging `dap: idling` and reaches `sleep`
within that same tick. After seeing `dap: idling`, the check evaluates `world.time > idle_from`
every 10 ms until it returns true. Because that evaluation runs in a later tick, `main_loop` is
asleep by the time the response arrives, and the check sends the pause request only then.

## A step left behind by a timeout

The `launcher_test` check "step timeout preserves execution state" (in the `inspect_spawned` group)
pauses inside a spawned `slow_double(6, 40)` (a 4 s sleep), steps onto the sleep, and runs
`step-over --timeout 1`, which times out with the world running. It then pauses inside a spawned
`slow_double(7, 20)` (a 2 s sleep), steps once, and runs `step-over --timeout 0.5`, which also
times out.

Waiting for a fixed interval and checking once that the world is not paused does not verify that
either proc actually woke. Instead, `slow_double` appends its first argument to the global list
`woken` after its sleep. The check empties `woken` before starting and, after both timeouts, polls
every 100 ms up to the test helpers' `TIMEOUT` deadline until both `6` and `7` appear in `woken`,
asserting on each poll and once more afterward that the world is not paused. If a leftover step
pauses either proc when it wakes, that proc stops before adding itself to `woken` and the check
fails instead of passing by timing.

## Attaching to a world whose debugger is unavailable

The `launcher_test` check `no_debugger` (in the `launch` group) attaches the launcher to a stand-in
world that sends `Hello`, `Unavailable` with a reason, and then `Disconnect`. The check asserts that
the output includes the initialization failure exactly once, includes "Detaching from this session",
and does not contain "reconnect".

The launcher's behavior lets the test synchronize on the disconnect without adding a new final log
line:

1. When the launcher's world reader receives `Unavailable`, it passes `Unavailable` to the debug
   adapter, stops reading, passes on the end of the connection, and only then drops its end of the
   connection.
2. When the debug adapter handles `Unavailable`, it prints the failure and "The world is running
   without debugging. Detaching from this session.", sends `terminated`, and drops its end of the
   connection.
3. The debug adapter handles events from the world and requests from the DAP client from a single
   queue, in the order they arrive.

`StandIn::listen` takes a closure instead of a plain function so the stand-in world can tell the
test when the launcher has closed the connection. The check waits for `terminated`, waits for that
close signal (by which point the reader has already passed the end of the connection to the debug
adapter), and then sends a `threads` DAP request and waits for its answer. Once `threads` is
answered, the debug adapter has handled the end of the connection and printed anything it would
about reconnecting, so the assertions follow immediately.

## Applies to

- `tests/launcher_test/src/main.rs`: `no_debugger`, `StandIn::listen`
- `tests/launcher_test_host/attach_host.dm`: `slow_double`, `woken`
- `tests/launcher_test/src/inspect.rs`: `steps_that_end_elsewhere`
- `tests/dap_test/src/groups/pausing.rs`: pause idle world check
- `tests/dap_test_host/main.dm`: `main_loop`, `idle_from`
