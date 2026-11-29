# String reference ownership in world tables

BYOND counts references to strings, and a reload writes string IDs into proc entries, type records,
mob entries, variable tables, built-in value lists, and bytecode. If a string's reference count
drops to zero while something still holds its ID, that ID can name a different string later. The
debugger tracks every string it installs in world tables and releases a reference only when
replacing its own string. Strings interned during assembly are tracked per assembly and owned by
whatever holds the resulting bytecode.

## BYOND's references and table tracking

BYOND manages string references differently across structures:

- Strings from the `.dmb` hold no reference that the debugger may release.
- When BYOND adds a proc entry, it takes a reference to the path and to each setting string, but
  none to the basename. Replacing one of those strings later releases BYOND's reference.
- An existing variable's entry holds a reference to its name string.
- The world's table of variable names holds a reference to each built-in variable's name string.
- Bytecode refers to strings by ID and holds no counted reference.

The debugger records every string it installs with one reference each and releases a reference only
when replacing a string it owns:

- `PROC_STRINGS`: strings in proc entries, keyed by proc and word. For a new proc, the path and
  setting strings created by the reload are recorded as held, while the debugger leaks its own
  reference to the basename.
- `TYPE_STRINGS`: strings in a type's record or mob entry, keyed by type and place.
- `TABLE_STRINGS`: strings in type variable tables created by the reload, keyed by type and
  variable name.
- `LISTED_STRINGS`: built-in value list entries written by the reload, keyed by type and name. Each
  entry holds a reference to its name and to its text value.

Strings from the `.dmb` are never released. A variable table that names an existing variable or a
built-in variable takes no reference of its own for the name. All tracking tables are cleared when
the world ends.

## Strings interned during assembly

When the assembler requests a string ID through `get_string_index`, `AssembleEnv` collects one
reference per distinct string in a `CodeStrings` value and transfers ownership to whatever holds the
assembled bytecode:

- **Failed assemblies** drop `CodeStrings`, releasing every reference immediately.
- **Hot reloads** collect strings across all code they assemble and move them into `KEPT_FOR_WORLD`
  when `append` succeeds, or when `append` fails after adding procs. A failure after adding only
  variables releases them. Replaced reload code stays in memory and can still run on sleeping
  frames, so reload strings stay held until the world ends.
- **Evaluations** store a reference to every string their bytecode names in each entry of the
  evaluation cache, releasing those references when the cache empties (the cache clears when full).
  Each run holds its own copy while executing. `Evaluation::run_stub` lists sleeping procs with a
  frame running the stub (`asleep_in`) before and after the call to determine whether the code is
  still running, because code can set `.` to a list and then sleep. A run's strings are released
  only when no new stub frame is asleep, the code contains no `spawn`, and the call returned its
  list or ended with a runtime error. When a new stub frame is asleep, the code contains a `spawn`
  (whose spawned block runs later from the same bytecode), or no list came back, the strings move to
  `KEPT_FOR_WORLD`. When a run is cut off by the world ending, it forgets its strings
  (`CodeStrings::forget`) along with the returned value instead of releasing them. Internal
  evaluations (`eval_with` and `skin::run`) follow the same rule.
- **Spawned evaluations** hold their strings from when they are queued (each queued `Spawn` carries
  the code and its strings), then per spawn number in `Spawns::running` once installed in
  `/proc/auxtools_spawn_stub`, until `spawn_done` applies the same rule.
- **Installed stub code** holds one additional reference per string so debugger reads of
  `/proc/auxtools_expr_stub` and `/proc/auxtools_spawn_stub` (disassembly, function breakpoints on a
  stub, and line breakpoint indexing, which reads every proc's source file operand) do not touch
  freed string IDs after a run is released. `Assembled::install` (used by `run_stub` and
  `next_spawn`) sets the stub's bytecode and records those references per stub in
  `HELD_BY_INSTALLED`, releasing the previous code's references when the next code is installed and
  forgetting them on world shutdown. (Hot reload runs its initializers in the stub with code whose
  strings are kept for the world.)

`KEPT_FOR_WORLD` is a mutex-guarded static set that holds at most one reference per string for the
lifetime of the world, taking no second reference for a string it already holds. When the world
shuts down, `KEPT_FOR_WORLD` is forgotten rather than released.

Variable name lookups through `get_variable_name_index` (backed by `variable_name_index`) create the
name string only for the lookup and release it immediately. A name found in the world's table of
variable names is already held by that table, and bytecode refers to it by its table index, so
assembly needs no reference of its own.

## Applies to

- `debug_server/src/hot_reload.rs`: `PROC_STRINGS`, `hold_setting`, `TYPE_STRINGS`,
  `TABLE_STRINGS`, `hold_table_strings`, `LISTED_STRINGS`, `hold_listed`, `inherit_listed`,
  `append_entries`, `append`, `assemble_with`
- `debug_server/src/reload_inherit.rs`: `copy_table_entry`
- `debug_server/src/assemble_env.rs`: `CodeStrings`, `KEPT_FOR_WORLD`, `HELD_BY_INSTALLED`,
  `Assembled::install`, `assemble`, `variable_name_index`, `get_string_index`,
  `get_variable_name_index`
- `debug_server/src/server/eval.rs`: `Evaluation::run_stub`, `eval_code`
- `debug_server/src/server/spawn.rs`: `Spawn`, `Spawns::running`, `next_spawn`, `spawn_done`
