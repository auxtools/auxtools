# Recording and reporting line and branch coverage

Coverage records source line hits (from DreamMaker `DbgLine` instructions) and bytecode branch hits
(from conditional and multiway control-flow instructions), pushes results when a world ends or may
be ending, and writes LCOV and Cobertura reports in the launcher.

## Recording in the world

Only `DEBUG` builds emit `DbgFile` and `DbgLine` (see
[`DbgFile` and `DbgLine`](0006-how-dbgfile-and-dbgline-are-read-and-kept.md)), so
`Request::Coverage` fails on worlds without debug information. `coverage::enter` reads the line from
the `DbgLine` operand (the frame's `line` field still holds the previous line until `DbgLine` runs)
and the file from the context's `filename`, which the preceding `DbgFile` set. The recorder copies a
file name the first time it sees its string ID so it never reads a string BYOND may have freed
before the report is built, and ignores lines at or above `MOST_LINES` so a large operand cannot
grow a file's hit vector without bound.

Branch coverage tracks the 14 conditional and multiway bytecode opcodes (`BRANCH_OPCODES`): binary
jumps (`Jnz`, `Jz`, `JmpOr`, `JmpAnd`, `JnzLoop`, `JzLoop`, `ForRange`, `ForRangeStep`,
`SetCacheJmpIfNull`, `SetCachePopJmpIfNull`) order distinct valid successors as
`[fallthrough, target]`, and multiway jumps (`Switch`, `PickSwitch`, `SwitchRange`, `PickProb`)
preserve first-occurrence table order (including encoded defaults where present). Destinations are
validated against instruction starts from `dmasm::scan_for` using unpatched bytecode
(`original_code` / `original_words`), deduplicated, and skipped when fewer than two distinct valid
successors remain. Unconditional jumps, `Try`, `Throw`, `Spawn`, `IterNext`, `KeyValueIter`,
`Test`, and `Pick` are excluded. Unlike line discovery, branch discovery retains the active line
across executable instructions on the same line so multiple decisions on one line map to it, while
excluding `HELPER_FILE`, line `0`, and lines at or above `MOST_LINES`.

While recording and nothing else needs the hook, `hear_only` starts with `Throw`, `DbgLine`, and
all 14 opcodes in `BRANCH_OPCODES` so every other opcode runs at native speed (see
[instruction hook](../auxtools/0008-how-the-instruction-hook-enters-from-byonds-dispatcher.md) and
[jump-table locking](../auxtools/0009-the-opcode-jump-table-is-rewritten-only-under-one-lock.md)).
The first time a decision runs in an unseen `(proc ID, bytecode address)`, the recorder scans its
unpatched bytecode and adds every valid successor's original opcode to a world-local monotonically
growing `HeardOpcodes` set. Whenever that set grows, `coverage::enter` calls `hear_all()` so the
next `rest()` (on the same instruction when resting) installs the expanded set and observes the
immediate successor without rewriting the jump table per branch. Because `hear_only` takes a lock
and rewrites the whole jump table, `rest()` returns at once unless `hears_all()` is true. Any code
that changes which opcodes are heard while resting must call `hear_all()` first so the next `rest()`
chooses the set again.

Pending decisions (`PendingBranch`) are keyed by BYOND proc instance ID (`argslist_idx`, see
[identifying frames](0001-identify-frames-by-proc-instance-id.md)) rather than context address so
tracking survives sleeps, nested evaluations, and recursive calls. At each hook entry, any pending
decision for the current instance is resolved first (incrementing the matching target if proc,
bytecode, and offset match, and clearing the pending entry even on mismatch) before recording a new
pending decision when the current instruction is a branch, so consecutive branches and
branch-to-`DbgLine` transitions both count accurately. `handle_runtime` clears any pending decision
for the failing frame so an error raised by a decision instruction (such as an infinite-loop check)
does not leak into a later call reusing the instance ID. `coverage::enter` also runs while the
server is held, counting world procs called by evaluations or reloads. Coverage and the profiler are
independent and can run together.

A line counts only if at least one instruction other than `DbgLine` or `DbgFile` follows its
`DbgLine` before the next `DbgLine` or `DbgFile`. `Code::lines_with_code` lists lines by this rule
and `coverage::enter` reads `DbgLine` through `original_dbg_line` (recovering both words if an
exact breakpoint is armed on `DbgLine`) and skips any `DbgLine` whose next original opcode is
`DbgLine` or `DbgFile`, keeping DreamMaker's inserted `.dme` position (see
[`DbgFile` and `DbgLine`](0006-how-dbgfile-and-dbgline-are-read-and-kept.md)) from listing a `.dme`
line with no code or counting a proc's first line twice per call. Zero-hit lines and branches come
from scanning every current proc's `original_code` when recording stops (`current_procs` and
`Recording::build_report`). Branch reporting excludes unlinked definitions removed by hot reload and
drops hits on branch sites not found then, while line hits are dropped for lines not found then.
Lines in `HELPER_FILE` and debugger helper procs installed by auxtools (`is_installed_helper`) are
omitted, so evaluated expressions are not counted though world procs they call (including
world-defined `auxtools_*` procs) are. After a reload, earlier line hits are reported against whatever that file and line hold at the end, earlier branch hits
from replaced bytecode are overlaid only when `(file, line, decision, opcode, successor count)`
matches the current proc, and resuming after a sleep does not count the line again.

## Ownership and delivery

One recording runs per world, owned by the requesting client (`Sessions::covering`). There is no
stop request, and a second `Request::Coverage` fails while one runs. Coverage is pushed unsolicited
because the CLI collects whole-world coverage from worlds that end themselves (unit-test worlds),
where no client can ask after the process exits. Recording ends on shutdown, reboot, or a possible
end (sending `Response::CoverageEnded` to the owner), or is discarded on owner disconnect
(`remove_client`) or panic recovery (`recover_from_panic`). A terminated or crashed world sends
nothing, and its coverage is lost.

On a clean shutdown, `world_shutting_down` builds and sends `CoverageEnded` before
`Response::ShuttingDown` while procs and strings are still loaded (building the report scans every
proc), and when it has just sent coverage it drains writers for `COVERAGE_PATIENCE` instead of its
usual wait. Two `world_del` branches are ambiguous. First, `del(world)` destroys the world and exits
with code `0` even when `world/Del()` raises a runtime error before `..()`, whereas an evaluated
`world.Del()` that fails leaves the world running (see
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
`Report::add`, summing line and branch hits (keyed by `(line, proc, decision, branch count)` so
block numbering is stable across merge orders and reboots) so a run with reboots gives one report. A
missing report decides the launcher's exit code only when the world itself exited `0`, while a
failed or terminated world keeps `WORLD_FAILED`. The launcher writes report files itself to keep
formatting code out of the debug library, by hand with no added dependency (a crate route through
`grcov` was rejected because it pulled in over a hundred packages). File names are DreamMaker's
debug file names with backslashes turned into slashes (see
[debug file names](../cli/0031-mapping-debug-file-names.md)). `Report::lcov` writes `BRDA` (`-` for
never-evaluated decisions and `0` for untaken siblings of evaluated decisions), `BRF`, and `BRH`
before `LF` and `LH`. `Report::cobertura` aggregates all decisions on each line into `branch="true"`
and `condition-coverage`, reports branch rates at root, package, and class levels (writing `0` when
no branches exist), and keeps `complexity="0"`.

## Applies to

- `debug_server/src/coverage.rs`: `Recording`, `HeardOpcodes`, `PendingBranch`, `BRANCH_OPCODES`,
  `discover_branches`, `enter`, `runtime_error`, `with_heard`, `start`, `stop`, `discard`,
  `current_procs`, `Recording::build_report`, `MOST_LINES`, `coverage_shutdown`
- `debug_server/src/code_index.rs`: `Code::lines_with_code`
- `debug_server/src/instruction_hooking.rs`: `rest`, `handle_runtime`, `original_dbg_line`
- `debug_server/src/lib.rs`: `DebugServerInstructionHook::handle_instruction`
- `debug_server/src/server/coverage.rs`: `Server::coverage`, `Server::coverage_ended`,
  `Server::world_may_end`
- `debug_server/src/server/sessions.rs`: `Sessions::covering`, `remove_client`,
  `world_shutting_down`, `wait_until_sent`, `COVERAGE_PATIENCE`
- `debug_server/src/server.rs`: `recover_from_panic`
- `debug_server/src/launched.rs`: `world_del`, `start`, `is_installed_helper`
- `auxtools/src/instruction_hook.rs`: `hears_all`, `hear_only`, `hear_all`
- `auxtools-protocol/src/messages.rs`: `Request::Coverage`, `Response::CoverageEnded`,
  `CoveredBranch`
- `auxtools-cli/src/coverage.rs`: `Report`, `Report::add`, `Report::lcov`, `Report::cobertura`
- `auxtools-cli/src/adapter/lifecycle.rs`: `Adapter::record_coverage`, `Adapter::connected`,
  `Adapter::start`
- `auxtools-cli/src/adapter.rs`: `LaunchArguments`
- `auxtools-cli/src/dap.rs`: `Output::coverage`
- `auxtools-cli/src/cli/launch.rs`: `report_coverage`, `run`, `WORLD_FAILED`
