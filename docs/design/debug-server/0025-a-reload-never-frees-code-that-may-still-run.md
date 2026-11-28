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

Even after preparation succeeds, `apply` can still record failures, for example when a name map or
a built-in variable cannot be written. These failures are reported to the client, and steps already
applied are not rolled back.

## Applies to

- `debug_server/src/hot_reload.rs`: `prepare`, `add_types`, `add_type_again`, `append`, `apply`,
  `UNSETTLED_TYPES`
- `debug_server/src/server/reload.rs`: `prepare_hot_reload`
- `debug_server/src/reload_reparent.rs`: `prepare`, `inherit_all_builtins`
