# Unlinking and reinserting changed appearances

BYOND stores appearances in a red-black tree ordered by its appearance comparator and threaded with
links to the next smaller and next larger node. Changing an appearance's icon or mouse pointer
changes its tree order, and BYOND's insert always allocates a new slot instead of moving an existing
entry, so `repoint` unlinks changed nodes with BYOND's own functions and reinserts them using
BYOND's comparator and node layout so BYOND can keep searching and rebalancing the tree.

## Finding unlink and rebalance

The recipes locate unlink and rebalance through the code that passes `"unique atomic images"` to a
call. The next call invokes the slot-release function, which calls unlink first and rebalance later:
rebalance is its second call on Windows and on Linux before `515.1644`, and its fourth call on Linux
from `515.1644`. Both take `(tree, node)` and return a node, using `cdecl` on Linux and `thiscall`
on Windows.

## Invariants and limits

- **Blank `0xFFFF` node.** Once there are more than 65,535 appearances, BYOND puts one blank node
  with ID `0xFFFF` (`UNUSED_ID`) into the tree with no ID-table entry. Code walking the tree must
  expect it and never look it up by ID, and the tree check accepts exactly one such node while
  rejecting any other node whose ID does not lead back to it. `hot_reload_test`'s "resource reload
  past 65,535 appearances" check only crosses this threshold because `make_many_appearances` creates
  66,000 objects each with its own name (and thus its own appearance), and nothing asserts the blank
  node exists, so lowering the count or sharing names lets the check pass without testing it.
- **Unlink, rebalance, and reinsertion.** After unlinking, the returned node goes to rebalance only
  when it is not red. Equal nodes always go left on reinsertion, which the duplicate check relies
  on, and a reinserted node equal to a neighbor is reported as a duplicate with both IDs kept.
- **Bounds recomputation.** `repoint` records which appearances show each changing one before
  unlinking or writing anything. Keep that order as a precaution, because it is not known whether
  unlinking or the writes would spoil a later read. Bounds are recomputed with BYOND's function for
  changed appearances and all appearances showing them (directly or through overlays and underlays),
  while those users stay linked. Each appearance in that set (both the changed appearances and their
  users) is ordered after the overlays and underlays it shows. When a cycle in overlays and
  underlays means that order cannot be completed, the appearances left over follow in discovery
  order and an appearance's bounds can be computed before an overlay's it shows.
- **Failure boundary.** Before anything changes, `repoint` returns `Err` with nothing touched
  (unsupported build, appearance manager not set up, or failed pre-change tree check). Once
  unlinking begins, it never returns `Err`: duplicates and a failed post-change check become
  warnings, the latter telling the user to restart the world because the change cannot be undone.
- **Build cap (`NEWEST_CHECKED`).** `find` refuses builds newer than `NEWEST_CHECKED` because the
  call positions and constant node and table offsets are only known to hold up to that build.
  Separate recipes for unlink and rebalance would not lift this cap, because the tree check verifies
  links, IDs, colors, table header, ID table, and capacity, but never reads icons, overlay and
  underlay lists, or mouse pointers.

## Applies to

- `auxtools/src/appearance_tables.rs`: offset constants, `UNUSED_ID`, `find`, `Appearances::insert`,
  `Appearances::check`, `shown_in`, `bounds_order`, `equal_neighbour`, `repoint`
- `auxtools/src/registry/linux.rs`: `APPEARANCE_RELEASE`, `APPEARANCE_RELEASE_EARLY`,
  `appearance_tree_unlink`, `appearance_tree_rebalance` recipes
- `auxtools/src/registry/windows.rs`: `APPEARANCE_RELEASE`, `appearance_tree_unlink`,
  `appearance_tree_rebalance` recipes
- `debug_server/src/resource_reload.rs`: `apply` (passes warnings on)
- `tests/hot_reload_test_host/resources.dm`: `make_many_appearances`
- `tests/hot_reload_test/src/main.rs`: "resource reload past 65,535 appearances" check
