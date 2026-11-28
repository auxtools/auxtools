# Staging hot reload changes and preserving running code

A hot reload modifies a running world whose active and sleeping frames continue executing the
bytecode they started with, and whose old call sites still refer to procs and variables by ID.
Because a reload comprises several steps that can fail, auxtools never frees or overwrites code
that may still run, and stages allocations and checks before writing changes to the running world.

## Keeping old code and staging preparation

- A reload never frees or rewrites code that may still run. Running and sleeping frames keep their
  old bytecode, and removed procs and variables stay allocated for both those frames and old call
  sites (see [removed definitions stay in the world](0028-removed-definitions-stay-in-the-world.md)).
- A reload allocates the tables it needs and checks its changes before writing to the running world.
  For parent changes, the new type tree and the new proc name maps are planned before any of them is
  applied.
- The world continues running its old code until the last preparation step succeeds: adding types
  (`add_types`), preparing code, preparing resources, appending new entries (`append`), and
  repointing resources.

## Unsettled types from a failed reload

New types are the exception to staged preparation. Because code and variables need a type to exist
before they can refer to it, `add_types` adds new types to the running world first. If preparation
fails afterward, those types remain allocated in the world (unused), and the error reports how many
were left behind.

Each type added by a failed reload stays recorded in `UNSETTLED_TYPES` along with its parent path
until a reload that adds it succeeds. When created, the type is initialized as a copy of its parent:
it shares the parent's variable tables, declared variables, and init proc, and receives its own
built-in values. Because of that sharing, a later reload that adds a new variable to the parent
reaches both the parent and the unsettled type, whereas a changed default or init proc reaches only
the parent.

When a later reload adds an unsettled type again, `add_types` handles two cases:

- **Same parent:** `add_type_again` always resets the type to what adding it fresh would produce. It
  calls `reparent::inherit_all_builtins` to inherit every built-in variable from the parent again,
  shares the parent's current variable tables, declared variables, and init proc, writes the new
  built-in values, and drops the type's cached appearance so new instances use the new values.
  Resetting unconditionally is simpler than comparing against the previous state, and it covers
  changes a comparison would miss (such as a parent whose transform changed when the parent itself
  was reparented, or a previous reset that failed partway and left the old record in place). The
  cost is a few leaked references to old tables and a dropped cached appearance on each retry.
  `add_types` returns which types it reset (along with how many new types it allocated) so `prepare`
  can include reset types among those whose appearance changed and emit the warning that verb and
  built-in variable changes apply only to new instances. Instances created from the unsettled type
  before the retry keep their existing values.
- **Different parent:** The reload is refused before anything is written, directing the user to
  revert the parent change or rebuild the `.dmb` and restart the world. Reparenting operates from a
  reparent request listing each moved type's own declarations, and a change set produces one only
  for types present in both source snapshots. Because a new type is not in the old snapshot, it
  cannot be reparented this way.

## Partial failures during apply

Once preparation succeeds, `apply` writes the prepared changes to the world step by step. Because a
reload keeps no undo log, steps that have already run are not rolled back if a later step fails. Any
failure is recorded in `HotReloadResult::failures`, the remaining steps still run, and the reload is
reported as applied.

A failure during preparation refuses the reload before `apply` starts and leaves the world running
its old code. Only unused allocations can be left behind: new types added by `add_types` (see
above), and new entries appended to BYOND's tables by `append` if `append` fails partway or
`resource_reload::apply` fails afterward (including new global variables in `global.vars` only in
the latter case, since `append` adds them last). The error lists the appended entries that remain.
The following checks run during preparation:

- Bytecode length limits for new proc code, the global init, and initializers run through the stub.
- Existence of `/proc/auxtools_expr_stub` when initializers must run.
- Creation of type variable tables and addition of new global variables.
- The reparent plan, which builds the new type tree and proc name maps ahead of time so writing
  them cannot fail.
- Built-in inheritance (`builtin_inherited`): `inherit::prepare` checks that hot reload supports
  writing each inherited built-in variable (unless the type keeps it in its variable table),
  refusing the reload with `PATH: VAR: built-in variable cannot be changed by hot reload` if not.
  Because dmasm sends only supported variables, this guards against the two lists disagreeing.
- Mob-only built-in variables (`key`, `sight`, `see_in_dark`, and `see_invisible`): these variables
  live in BYOND's mob table, so writing them on a non-mob type fails. `mob_writes_fit` checks them
  in `prepare` for each type with a changed built-in default (refusing the reload with
  `PATH: VAR: built-in variable exists only on mob types`) and in `add_types` before a type is
  added or reset (checking against the parent for a new type, which becomes a mob type only if its
  parent is one). Because dmasm sends these variables only for mob types, this guards against a
  request it would not make. The same failure cannot occur through reparenting, because dmasm
  refuses a parent change that changes what a type's instances are (such as `/obj` to `/mob`).

What can still fail once `apply` starts is limited to:

- **Allocations in BYOND's tables:** Growing a type's proc name map or the world's proc name map
  (for unlinking, linking, or renaming procs), creating a type's proc list or built-in value list,
  copying a type's transform or color matrix, creating strings when a built-in variable is
  inherited, and giving the global init stub or an initializer its own bytecode. These fail only
  when memory runs out, and checking them ahead of time would require preallocating every write.
- **Local variable names:** Copying a proc's code so new calls show its new local variable names. If
  this fails, the new code is still installed, and new calls show the old names.
- **Client appearances:** Sending updated appearances to clients after the reload.
- **Validated ID lookups:** Lookups by an ID that preparation already validated, which cannot fail
  in practice.

A runtime error raised by an initializer that `apply` runs is reported as a warning rather than a
failure, because it is DM code running.

## Applies to

- `debug_server/src/hot_reload.rs`: `prepare`, `add_types`, `add_type_again`, `append`, `apply`,
  `UNSETTLED_TYPES`, `mob_writes_fit`
- `debug_server/src/server/reload.rs`: `prepare_hot_reload`
- `debug_server/src/reload_reparent.rs`: `prepare`, `inherit_all_builtins`
- `debug_server/src/reload_inherit.rs`: `prepare`
