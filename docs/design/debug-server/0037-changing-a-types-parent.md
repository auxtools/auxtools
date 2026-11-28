# Changing a type's parent

A reload can change the parents of several types at once, including moving a type into another
subtree whose own parent also changes. In a proc entry, `NONE` as the next override marks a
declaration or an override of a built-in proc such as `New()` that has no code. When a type changes
parent, DreamMaker either refuses such a proc or links it to the new parent's proc.

Reparenting stages the new type tree and name maps in a fixed order before writing anything to the
world (see [preparing reloads before writing to the world](0025-a-reload-never-frees-code-that-may-still-run.md)):

- All new parents are looked up by path before any change is staged, so every lookup sees the world
  as it was.
- A new parent that is a subtype of the moved type is refused.
- Parent changes are staged from the outermost type inward, sorted by depth, so a nested change
  sees the ancestry given by the outer change.
- For each of the type's own procs whose next override lies outside the type's own chain, the
  reload sets the next override to the first proc of that name in the new parent's lookup, unless
  that lookup entry is marked as not linking. Otherwise, it sets `NONE`.

While reparenting is staged, the new parents live in a global map, `STAGED_PARENTS`. While that map
is active, `parent_of` returns the staged parent when one exists. Every ancestry lookup during
preparation (`type_and_ancestors`, `TypeVars`, and the assembler's type lookups) goes through
`parent_of`, so preparation sees the new hierarchy before anything is written to the world. The map
is kept global rather than in the reload's own state because the assembler's lookups and about a
dozen helpers read it through `parent_of`, and passing the map explicitly would change every
signature on that path.

To keep staged parents from remaining visible between reloads, `reparent::prepare` returns a
`#[must_use]` guard, `StagedParents`, which `hot_reload::prepare` holds until it returns. Creating
the guard initializes an empty map, and dropping it clears the map on every return path and when a
panic unwinds.

## Applies to

- `debug_server/src/reload_reparent.rs`: `prepare`, `prepare_one`, `StagedParents`, `parent_of`
