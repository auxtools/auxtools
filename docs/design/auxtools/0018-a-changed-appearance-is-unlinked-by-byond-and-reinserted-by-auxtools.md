# Unlinking and reinserting changed appearances

BYOND stores appearances in a red-black tree ordered by its appearance comparator and threaded with
links to the next smaller and next larger node. Changing an appearance's icon or mouse pointer
changes its tree order, and BYOND's insert always allocates a new slot instead of moving an existing
entry, so `repoint` unlinks changed nodes with BYOND's own functions and reinserts them using
BYOND's comparator and node layout so BYOND can keep searching and rebalancing the tree.

## Finding unlink, rebalance, and layout offsets

Both unlink and rebalance take `(tree, node)` and return a node, using `cdecl` on Linux and
`thiscall` on Windows.

- **Windows:** `appearance_tree_unlink` and `appearance_tree_rebalance` match each function's own
  code directly with no call hops.
- **Linux rebalance:** `appearance_tree_rebalance` anchors on its appearance-sized sentinel
  allocation branch (`0xE8` before `516.1648`, `0xEC` from `516.1648`) and verifies both directions
  of the control-flow edge, that the allocation branch jumps back immediately after the prologue's
  `je` and that the prologue's `je` targets the allocation block.
- **Linux unlink:** GCC keeps 21 identical copies of the tree-unlink template instantiation in
  `libbyond.so`, so signature matching alone is ambiguous. The resolver matches all candidates by
  unlink's own entry and tree-check bytes, resolves `appearance_tree_rebalance` independently, finds
  the release path that calls that rebalance after testing the returned node's 16-bit color, checks
  that the release color displacement matches rebalance's color offset, and accepts only the unique
  unlink candidate called immediately before that color test.
- **Manager global:** `appearance_manager` anchors directly on the ID-table lookup accessor
  (`GetAppearanceById`) with no call hops, rather than hopping out of `appearance_send`.
- **Layout offsets:** Every node link (`left`, `right`, `parent`, `larger`, `smaller`), node
  metadata (`id`, `color`, `refcount`), manager field (`tree`, `table`, `capacity`), and payload
  field (`icon`, `overlays`, `underlays`, all three 8-byte mouse pointers, and the three extra
  appearance-ID slots following the mouse pointers) is read from BYOND's machine code into
  `AppearanceLayout` through `RegMemDisp` or verified retain-call recipes. `smaller` and `larger`
  come from the threaded-list tail targeted by unlink's first `je`. On Linux, comparator and
  pointer recipes read through `EBX` rather than `ESI`, and `APPEARANCE_INSTALL_TABLE` and early
  `appearance_node_refcount` anchor after the alignment gap, because GCC emits `lea esi, [esi+0x0]`
  as a multi-byte NOP that `RegMemDisp` on `ESI` would count as displacement `0`.
- **Ownership, setters, and refcount wrappers:** `appearance_retain`, `appearance_release`,
  `appearance_set`, `appearance_turf_gc`, and `appearance_misc_release` anchor directly on their own
  functions or verified wrapper-to-immediate tail jumps. `appearance_turf_set` and the obj, mob,
  area, and image holder table and count globals are extracted from `appearance_set`'s tag switch
  table (`0x01`, `0x02`, `0x03`, `0x04`, `0x0D`) on Windows and early Linux (`< 515.1644`), and
  matched by identity against `inc_ref_count` tag checks inside `appearance_set`'s `.text` body on
  Linux `515.1644+` (because separate-code linking places `.rodata` outside the executable segment);
  turf table globals come from `appearance_turf_set` and `appearance_turf_gc`. Every holder and step
  field offset (`HolderLayout`: obj/mob primary and secondary slots, area and image slots, turf
  record appearance/misc/pinned fields, and node `step_x`/`step_y`) is extracted from executable
  instructions in `appearance_set` and `appearance_turf_gc`. `appearance_set` takes
  `(tag, id, appearance)` via `regparm(3)` (`eax`, `edx`, `ecx`) on Linux and `cdecl` on Windows;
  `appearance_retain`, `appearance_release`, `appearance_misc_release`, and `appearance_turf_gc`
  take one stack argument on both platforms.

## Invariants and limits

- **Fail-closed symbol and layout validation.** `find` and `check_recipes` share
  `resolve_and_validate`, which checks `AppearanceLayout` and `HolderLayout` (alignment, pairwise
  non-overlap, 3x8-byte mouse pointers with data at `+4`, 3 consecutive extra appearance-ID slots
  after the pointers, and exact expected offsets for the running platform and BYOND series),
  requires callable appearance symbols, global accessors, and layout recipes to match in executable
  sections with distinct non-zero addresses, and requires every manager, connection, holder, turf,
  and type-cache global to occupy non-overlapping 4-byte aligned ranges within writable sections.
  This replaces a `NEWEST_CHECKED` cap for resource reload, so newer builds work when every recipe
  and validation check passes and fail closed if BYOND moves a field or section. Live pointer checks
  happen in `Appearances::new`, which rejects a null manager and rejects a null ID table whenever
  capacity is non-zero or the tree root is non-null, while allowing a null table for an empty tree
  with zero capacity.
- **Blank `0xFFFF` node.** Once there are more than 65,535 appearances, BYOND puts one blank node
  with ID `0xFFFF` (`UNUSED_ID`) into the tree with no ID-table entry. Code walking the tree must
  expect it and never look it up by ID or select it as a merge source or survivor, and the tree
  check accepts exactly one such node while rejecting any other node whose ID does not lead back to
  it. All inner child and parent walks in `Appearances::check` are bounded by `MAX_TREE_DEPTH` so a
  corrupted cycle fails instead of looping, and the final node's `larger` thread must be null.
- **Unlink, rebalance, and reinsertion.** After unlinking, the returned node goes to rebalance only
  when it is not red. Equal nodes always go left on reinsertion, so equal appearances form a
  contiguous run in the threaded list. All changed nodes are reinserted into a valid tree before
  calling any BYOND routine capable of releasing an appearance.
- **Fail-closed duplicate merging.** When a resource reload makes appearances compare equal,
  `repoint` groups each equivalence class (excluding `0xFFFF`), prefers an unchanged resident ID as
  survivor (otherwise an unmovable changed ID or the smallest ID), and runs a non-mutating
  ownership census before merging each duplicate. The census accounts for direct holders (objs,
  mobs, areas, images, obj/mob lazy appearance cache slots at `+0x68` and `+0x6C`, and non-pinned
  shared turf records), per-type appearance cache entries (which BYOND retains on populate and
  `forget_type_appearance` must release after resolving `release_fn` before clearing the slot), and
  live parent appearance references (each overlay and underlay list occurrence, counting repeats,
  plus the three extra appearance-ID slots). A duplicate is merged only when its live strong
  refcount equals the accounted movable count exactly and checked `u32` refcount headroom exists for
  all pins, transferred references, copied turf misc entries and children, and temporary retains of
  repeated children; anything with unaccounted references (such as a `0x3A` DM appearance value, a
  connected client cache, a step-offset appearance with non-zero `+0x54` or `+0x58`, a pinned turf
  record with non-zero `+0x10`, a turf overlay list at `+0x0C`, or a self-reference) or exhausted
  headroom is left in place with a warning.
- **Reference balance, GC, and parent rebuild invariants.** The survivor stays pinned across the
  entire equivalence class so `appearance_turf_gc(1)` (run with its timestamp guard zeroed to
  collect replaced shared turf records) cannot free it before later duplicates redirect live owners
  to it. Obj/mob `+0x68` and `+0x6C` are lazy `GetAtomAppearance` caches cleared to `0xFFFF` so
  BYOND recomputes them on next read. Interned misc entries are shared by value and must never be
  mutated in place, so parent overlay and underlay replacements are interned and retained before
  unlinking the parent (rolling back on error) and any already-rebuilt parents remain queued for
  cascading collisions, bounds recomputation, and resends even on partial failure. Duplicates are
  freed only through BYOND's own reference-counted release, never raw tree-release, and released IDs
  are excluded from resends.
- **Bounds recomputation.** `repoint` records which appearances show each changing one before
  unlinking or writing anything, recomputes bounds in topological order (users after the overlays
  and underlays they show), and recomputes bounds again for surviving touched nodes whenever parent
  rebuilds occurred. When a cycle in overlays and underlays means that order cannot be completed,
  the appearances left over follow in discovery order and an appearance's bounds can be computed
  before an overlay's it shows.
- **Failure boundary.** Before anything changes, `repoint` returns `Err` with nothing touched
  (unsupported build, failed recipe or layout validation, uninitialized manager or table, or failed
  pre-change tree check). Once unlinking begins, it never returns `Err`: unmerged duplicates and a
  failed post-change check become warnings, the latter telling the user to restart the world because
  the change cannot be undone.

## Applies to

- `auxtools/src/appearance_tables.rs`: `AppearanceLayout`, `HolderLayout`, `resolve_and_validate`,
  `check_module`, `find`, `release_fn`, `Appearances::new`, `Appearances::insert`,
  `Appearances::check`, `Appearances::census`, `Appearances::equal_class`,
  `Appearances::merge_duplicate`, `Appearances::rebuild_parent`, `shown_in`, `bounds_order`,
  `repoint`
- `auxtools/src/raw_types/misc.rs`: `add_ref`, `refcount`
- `auxtools/src/runtime_tables.rs`: `forget_type_appearance`, `intern_misc`,
  `intern_misc_unretained`, `misc_intern_available`
- `debug_server/src/hot_reload.rs`: `apply` (propagates `forget_type_appearance` failures)
- `auxtools/src/registry.rs`: `resolve_with_trace`, `resolve_traced`,
  `resolve_appearance_unlink_tail`, `resolve_appearance_set_member`
- `auxtools/src/registry/linux.rs`: `resolve_custom`, `appearance_manager`,
  `appearance_tree_unlink`, `appearance_tree_rebalance`, `appearance_retain`, `appearance_release`,
  `appearance_set`, `appearance_turf_gc`, `appearance_misc_release`, and appearance layout and
  holder recipes
- `auxtools/src/registry/windows.rs`: `resolve_custom`, `appearance_manager`,
  `appearance_tree_unlink`, `appearance_tree_rebalance`, `appearance_retain`, `appearance_release`,
  `appearance_set`, `appearance_turf_gc`, `appearance_misc_release`, and appearance layout and
  holder recipes
- `auxtools/examples/check_recipes.rs`: appearance layout validation
- `debug_server/src/resource_reload.rs`: `apply` (passes warnings on)
