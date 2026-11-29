# Blocking client requests while the debugger runs DM

The debug server handles client requests from the instruction hook between DM instructions, and the
same hook also sees DM instructions executed by the debugger itself. To prevent a request from
starting inside another request (such as a pause request entering a nested pause loop while a pause
is waiting for an evaluation), the instruction hook handles no requests, takes no step actions, and
never pauses while the server is held (see
[holding and lending the debug server](0053-holding-and-lending-the-debug-server.md)).

The debugger runs DM code of its own:

- evaluating an expression while the world is paused and the pause loop waits for the result
- assembling an expression, which can call procs such as `text2path()` and `fcopy_rsc()`
- reading a type path for a hover through the evaluation stub
- assembling a hot reload, which may evaluate DM to resolve paths and resources
- letting go of the last reference to a datum, whose `Del()` runs (for example when a pause ends and
  the paused state is dropped)

Because the server is held throughout every request and entry point, this guard covers every DM run
initiated while the server is held (including expression evaluation and assembly in
`eval_expr_plain`, direct reads in `read_expr`, hot reloads in `apply_hot_reload`, data breakpoint
checks, and dropping values). Code that runs DM no longer sets any flag, though the server still
configures the instruction hook to receive every instruction (`hear_all`) before running its own DM
code. While the server is held, `DebugServerInstructionHook::handle_instruction` routes through
`overhear` and `runs_while_held` without processing requests, stepping, or pausing, and
`handle_runtime` does not pause either. Because of this guard, a pause cannot interrupt a
long-running evaluation, and a client that needs to leave waits only a short time for the answer
instead.

When handling requests, `Server::process` handles every pending request in a single pass and pauses
afterward if any request asked for a pause. The pause flag is accumulated with `|=` rather than
`||`, because short-circuiting with `||` would dequeue and drop every remaining request once an
earlier request asked for a pause.

## Applies to

- `debug_server/src/lib.rs`: `DebugServerInstructionHook::handle_instruction`, `overhear`
- `debug_server/src/instruction_hooking.rs`: `Server::handle_instruction`, `runs_while_held`,
  `handle_runtime`
- `debug_server/src/server/eval.rs`: `eval_expr_plain`
- `debug_server/src/server/reading.rs`: `read_expr`
- `debug_server/src/server/reload.rs`: `apply_hot_reload`
- `debug_server/src/server.rs`: `Server::process`
