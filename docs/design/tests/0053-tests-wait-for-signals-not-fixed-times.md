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

## Applies to

- `tests/launcher_test_host/attach_host.dm`: `slow_double`, `woken`
- `tests/launcher_test/src/inspect.rs`: `steps_that_end_elsewhere`
- `tests/dap_test/src/groups/pausing.rs`: pause idle world check
- `tests/dap_test_host/main.dm`: `main_loop`, `idle_from`
