# What an evaluation caches and returns

Evaluated expressions are compiled, assembled, and run in the evaluation stub. Caching, sleep and
background detection, and expansion paths follow what BYOND does and what can change between runs.

- **Compilation cache:** Compiled bytecode and compile errors are cached under `EvalCodeKey`, which
  includes the code generation advanced by every hot reload (including `add_types` within a reload)
  and every `Request::Defines`, so a cached compile error goes stale exactly when the code it was
  compiled against changes. Assembly failures (`CodeError::assembly`) are not cached because
  assembly looks up the world's resources, procs, and paths, which can change without a reload (for
  example, a resource file created for the debugger), so the next evaluation retries. Clearing the
  cache when full releases the reference each entry holds to every string its bytecode names (see
  [who holds references to strings](0034-who-holds-references-to-strings.md)).
- **Sleeping and backgrounded evaluations:** `world.loop_checks` (after about a million loop
  iterations) and `set background = 1` move a proc to the background, where it sleeps periodically.
  Code that sleeps or goes to the background keeps running without a result and replies with
  `still_running` set. `Evaluation::run_stub` detects sleeping by listing sleeping stacks with a
  stub frame before and after the call (`asleep_in`), not from the return value, because code can
  set `.` to a list and then sleep. A new sleeping stub frame means still running even if a list
  came back, except that code containing a `spawn` returns its list anyway because its spawned
  blocks also show up as sleeping stub frames.
- **Background flag:** On BYOND 516 and later (`background_known`), the background flag is read
  along the sleeping stack from the stub frame through every callee down to the innermost frame,
  because BYOND sets it on the frame whose loop tripped `world.loop_checks` (which can be a proc
  the evaluation called while the stub frame's own flag stays `0`). When no new sleeping stub frame
  is found, the flag is read from the context the evaluation's last instruction ran in. Before
  BYOND 516, the reply cannot tell sleeping from backgrounded.
- **Expansion paths:** Only plain expressions get Variables-view expansion paths. A statement body
  gets none, because expanding re-evaluates the path and the body has side effects.

## Applies to

- `debug_server/src/server/eval.rs`: `EvalCodeKey`, `CodeError::assembly`, `compile_and_run_expr`,
  `background_known`, `handle_eval`, `eval_code`, `Evaluation::run_stub`, `asleep_in`
- `debug_server/src/hot_reload.rs`: `code_changed`, `add_types`
