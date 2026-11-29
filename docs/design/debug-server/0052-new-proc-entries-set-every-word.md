# Building new proc entries explicitly

A hot reload adds four kinds of proc entries to BYOND's proc table: new procs and verbs, `in` list
procs, type init procs (`TYPE/proc/(init)`), and prefab init procs (`TYPE/proc/(map_init)`).
`NewEntry` constructs every added entry by explicitly setting all eleven 32-bit words from the
reload's own data rather than copying an existing proc entry, so existing procs in the world cannot
leak their settings, locals, parameters, or paths into new entries.

## What DreamMaker writes

Inspection of the proc table in a DreamMaker-built world running under DreamDaemon 516.1689 shows
the layout that new entries match:

- A proc's flags word contains only the bits for its `set` settings, defaulting to `0x4`
  (`waitfor`), with no flag bits set above `0x3FF`.
- The settings word is `0xFF` for any proc without `set src` or `set invisibility`.
- Every proc with no locals and every proc with no parameters references the same shared empty misc
  table in that word.
- Type and prefab init procs use `NONE` (`0xFFFF`) for name, desc, category, basename, and next
  override, and each type's init proc is named after that type.

## How a reload builds an entry

`NewEntry` populates each of the eleven words (path, name, desc, category, basename, flags,
settings, bytecode, locals, parameters, and next override) directly:

- Flags and settings start from `ProcSettings::default()` (`0x4` and `0xFF`), and name, desc, and
  category start as `NONE`. A new proc or verb then applies its own settings, including its name,
  desc, and category.
- A new proc or verb receives both its path and basename. A type or prefab init proc receives its
  path (`TYPE/proc/(init)` or `TYPE/proc/(map_init)`) with `NONE` for its basename, and an `in` list
  proc has `NONE` for both.
- An entry with no locals or no parameters shares the world's empty misc table found on an existing
  proc by `empty_table` (see
  [choosing variable IDs for new locals and parameters](0032-choosing-var-ids-for-new-locals-and-parameters.md)).
  When the entry is added to BYOND's proc table, the reload takes a reference to the shared empty
  table for each of the entry's locals and parameters words that names it, following the same
  reference-counting convention as a shared locals table (see
  [empty misc tables and locals-table references](0033-empty-misc-tables-and-table-references.md)).
  A table the reload creates for an entry is never empty, so an empty table on a new entry is always
  the shared one.
- The next override word is set to `NONE` and updated only when a new proc or verb is linked into
  its type's override chain.
- A type's init proc is always named after the type it belongs to, even when its current init proc
  is its parent's because it has no initializers of its own (whether the type is a new subtype or a
  type built into the world that gains its first initializer by hot reload).

## Applies to

- `debug_server/src/hot_reload.rs`: `NewEntry`, `empty_table`, `new_locals`,
  `reference_empty_tables`, `StagedInstances::find_or_add`, `in_list_proc`, `prepare_init_proc`,
  `prepare_new_proc`
