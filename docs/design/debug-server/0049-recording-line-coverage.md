# Recording and reporting line coverage

Line coverage records line hits only (no branch or proc coverage) by counting DreamMaker `DbgLine`
instructions, pushes results when a world ends or may be ending, and writes LCOV and Cobertura
reports in the launcher.

## Recording in the world

Only `DEBUG` builds emit `DbgLine` and `DbgFile` (see
[`DbgFile` and `DbgLine`](0006-how-dbgfile-and-dbgline-are-read-and-kept.md)), so
`Request::Coverage` fails on worlds without debug information. `coverage::enter` reads the line from
the `DbgLine` operand (the frame's `line` field still holds the previous line until `DbgLine` runs)
and the file from the context's `filename`, which the preceding `DbgFile` set. The recorder copies a
file name the first time it sees its string ID so it never reads a string BYOND may have freed
before the report is built, and ignores lines at or above `MOST_LINES` so a large operand cannot
grow a file's hit vector without bound.

While recording and nothing else needs the hook, `hear_only` limits it to `Throw` and `DbgLine` so
every other opcode runs at native speed (see
[instruction hook](../auxtools/0008-how-the-instruction-hook-enters-from-byonds-dispatcher.md) and
[jump-table locking](../auxtools/0009-the-opcode-jump-table-is-rewritten-only-under-one-lock.md)).
Because `hear_only` takes a lock and rewrites the whole jump table and hearing `DbgLine` reaches
`rest()` on every line, `rest()` returns at once unless `hears_all()` is true. Any code that changes
which opcodes are heard while resting must call `hear_all()` first so the next `rest()` chooses the
set again. `coverage::enter` also runs while the server is held, counting world procs called by
evaluations or reloads. Coverage and the profiler are independent and can run together.

A line counts only if at least one instruction other than `DbgLine` or `DbgFile` follows its
`DbgLine` before the next `DbgLine` or `DbgFile`. `Code::lines_with_code` lists lines by this rule
and `coverage::enter` skips any `DbgLine` whose next instruction is `DbgLine` or `DbgFile`, keeping
DreamMaker's inserted `.dme` position (see
[`DbgFile` and `DbgLine`](0006-how-dbgfile-and-dbgline-are-read-and-kept.md)) from listing a `.dme`
line with no code or counting a proc's first line twice per call. Zero-hit lines come from
disassembling every proc's `original_code` when recording stops, dropping hits on lines not found
then. Lines in the launcher's helper file (`HELPER_FILE`) are omitted, so evaluated expressions are
not counted though world procs they call are. After a reload, earlier hits are reported against
whatever that file and line hold at the end, and resuming after a sleep does not count the line
again.

## Ownership and delivery

One recording runs per world, owned by the requesting client (`Sessions::covering`). There is no
stop request, and a second `Request::Coverage` fails while one runs. Coverage is pushed unsolicited
because the CLI collects whole-world coverage from worlds that end themselves (unit-test worlds),
where no client can ask after the process exits. Recording ends on shutdown, reboot, or a possible
end (sending `Response::CoverageEnded` to the owner), or is discarded on owner disconnect
(`remove_client`) or panic recovery (`recover_from_panic`). A terminated or crashed world sends
nothing, and its coverage is lost.

On a clean shutdown, `world_shutting_down` builds and sends `CoverageEnded` before
`Response::ShuttingDown` while procs and strings are still loaded (building the report disassembles
every proc), and when it has just sent coverage it drains writers for `COVERAGE_PATIENCE` instead of
its usual wait. Two `world_del` branches are ambiguous. First, `del(world)` destroys the world and
exits with code `0` even when `world/Del()` raises a runtime error before `..()`, whereas an
evaluated `world.Del()` that fails leaves the world running (see
[ending and rebooting](../cli/0010-ending-and-rebooting-a-world.md)), and the debug server cannot
tell the two apart (this is common: unit-test runs ending with `del(world)` after a failing
`world/Del()` must still get their report). Second, a world can call `del(world)` inside
`world/Reboot()`, so the rebooting branch can run for a world that is ending. In both branches,
`world_may_end` sends `CoverageEnded` with everything so far, waits up to `COVERAGE_PATIENCE`
(`wait_until_sent`) until that frame is written to the owner's connection because an exiting process
does not wait for the writer thread (see [client connections](0017-client-connections.md)), and
starts a new recording for the same owner only if that owner is still connected. If the world keeps
running the client sums the parts, and in a real reboot the new recording is discarded when the
world unloads (`coverage_shutdown`).

## Launcher collection and reports

`auxtools launch --lcov` and `--cobertura` record from the world's first instruction. Whenever
coverage is requested, even with `--no-hot-reload`, `Adapter::start` sets `AUXTOOLS_DEBUG=wait` so
the world waits for `Request::Configured` (see
[attaching to DreamDaemon](0021-attaching-to-a-launched-dreamdaemon.md)), and on every connection
(first load and each reconnect after a reboot) `Adapter::connected` sends `Request::Coverage` before
`Configured` so global initializers are covered on every world load. If the request fails, the
launcher says coverage is disabled and lets the world run. Launcher-managed coverage is CLI-only:
`LaunchArguments::coverage` is `#[serde(skip)]` so a DAP launch request cannot set it, and
`Output::coverage` does nothing for a DAP client.

The launcher collects every `CoverageEnded` until the world process exits and merges them by file in
`Report::add`, summing hits so a run with reboots gives one report. A missing report decides the
launcher's exit code only when the world itself exited `0`, while a failed or terminated world keeps
`WORLD_FAILED`. The launcher writes report files itself to keep formatting code out of the debug
library, by hand with no added dependency (a crate route through `grcov` was rejected because it
pulled in over a hundred packages). File names are DreamMaker's debug file names with backslashes
turned into slashes (see [debug file names](../cli/0031-mapping-debug-file-names.md)), and
`Report::cobertura` writes branch rates and complexity as `0` because only lines are recorded.

## Applies to

- `debug_server/src/coverage.rs`: `Recording`, `enter`, `start`, `stop`, `discard`,
  `lines_with_code`, `MOST_LINES`, `coverage_shutdown`
- `debug_server/src/code_index.rs`: `Code::lines_with_code`
- `debug_server/src/instruction_hooking.rs`: `rest`
- `debug_server/src/lib.rs`: `DebugServerInstructionHook::handle_instruction`
- `debug_server/src/server/coverage.rs`: `Server::coverage`, `Server::coverage_ended`,
  `Server::world_may_end`
- `debug_server/src/server/sessions.rs`: `Sessions::covering`, `remove_client`,
  `world_shutting_down`, `wait_until_sent`, `COVERAGE_PATIENCE`
- `debug_server/src/server.rs`: `recover_from_panic`
- `debug_server/src/launched.rs`: `world_del`, `start`
- `auxtools/src/instruction_hook.rs`: `hears_all`, `hear_only`, `hear_all`
- `auxtools-protocol/src/messages.rs`: `Request::Coverage`, `Response::CoverageEnded`
- `auxtools-cli/src/coverage.rs`: `Report`, `Report::add`, `Report::cobertura`
- `auxtools-cli/src/adapter/lifecycle.rs`: `Adapter::record_coverage`, `Adapter::connected`,
  `Adapter::start`
- `auxtools-cli/src/adapter.rs`: `LaunchArguments`
- `auxtools-cli/src/dap.rs`: `Output::coverage`
- `auxtools-cli/src/cli/launch.rs`: `report_coverage`, `run`, `WORLD_FAILED`
