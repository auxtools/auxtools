# What an evaluation caches and returns

Evaluated expressions are compiled, assembled, and run in the evaluation stub. Three aspects of
compilation, execution, and result inspection determine what the debug server caches and returns:

- **Compilation cache:** Compiled evaluation bytecode is cached by `EvalCodeKey`, which combines the
  code generation (incremented by every hot reload), the command, the parameter names, and the type
  of `src`. Compile errors are cached. Assembly failures (`CodeError::assembly`) are not cached
  because assembly looks up the world's resources, procs, and paths, which can change without a
  reload (for example, when a resource file is created for the debugger), so the next evaluation
  tries again. The cache holds at most `EVAL_CODE_KEPT` (256) entries and is cleared when full. Each
  entry holds a reference to every string its bytecode names, and clearing the cache releases those
  references (see `0034-who-holds-references-to-strings.md`).
- **Sleeping and backgrounded evaluations:** Background procs sleep periodically.
  `world.loop_checks` moves a proc to the background after about a million loop iterations, and
  `set background = 1` does so as well. Code that sleeps or moves to the background keeps running
  without producing a result, so the evaluation replies with `still_running` set.
  `Evaluation::run_stub` detects this by listing sleeping procs with a frame running the evaluation
  stub (`asleep_in`) before and after the call rather than inspecting the returned value, because
  code can set `.` to a list and then sleep. A sleeping stub frame present after the call that was
  not asleep before means the code is still running even if a list came back, except when the code
  contains a `spawn` (whose spawned blocks also appear as sleeping stub frames), which still returns
  that list. On BYOND 516 and later, where BYOND's background flag can be read (`background_known`),
  the flag is read along the sleeping stack whenever a new sleeping stub frame is present, from the
  stub frame through every frame it called down to the innermost frame, and the code counts as moved
  to the background if any of those frames has the flag set. Checking callees is necessary because
  BYOND sets the flag on the frame whose loop tripped `world.loop_checks`, which can be a proc the
  evaluation called while the stub frame's own flag stays 0. When no new sleeping stub frame is
  found, the check falls back to the context the last instruction of the evaluation ran in. The
  message then states which happened: "BYOND moved the code to the background" or "the code slept".
  On older BYOND builds, it reports that the code slept or was moved to the background. These
  messages point to `eval --spawn --wait` to wait for a result.
- **Expansion paths:** Expanding a result in the Variables view re-evaluates a path built from the
  original expression. Because an evaluated statement body has side effects, only plain expressions
  receive an expansion path. Statement bodies receive none, so expanding their result never runs the
  body again.

## Applies to

- `debug_server/src/server/eval.rs`: `EvalCodeKey`, `CodeError::assembly`, `compile_and_run_expr`,
  `background_known`, `handle_eval`, `eval_code`, `Evaluation::run_stub`, `asleep_in`
