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
  metadata (`id`, `color`), manager field (`tree`, `table`, `capacity`), and payload field (`icon`,
  `overlays`, `underlays`, and all three 8-byte mouse pointers) is read from BYOND's machine code
  into `AppearanceLayout` through `RegMemDisp` recipes. `smaller` and `larger` come from the
  threaded-list tail targeted by unlink's first `je`. On Linux, comparator and pointer recipes read
  through `EBX` rather than `ESI`, and `APPEARANCE_INSTALL_TABLE` anchors after the alignment gap,
  because GCC emits `lea esi, [esi+0x0]` as a multi-byte NOP that `RegMemDisp` on `ESI` would count
  as displacement `0`.

## Invariants and limits

- **Fail-closed symbol and layout validation.** `find` and `check_recipes` share
  `resolve_and_validate`, which checks `AppearanceLayout` (alignment, pairwise non-overlap,
  3x8-byte mouse pointers with data at `+4`, and exact expected offsets for the running BYOND
  series), requires callable appearance symbols, global accessors, and layout recipes to match in
  executable sections with distinct non-zero unlink and rebalance addresses, and requires
  `appearance_manager`, `connection_count`, and `connections` to occupy non-overlapping 4-byte
  aligned ranges within writable sections.
  This replaces a `NEWEST_CHECKED` cap for resource reload, so newer builds work when every recipe
  and validation check passes and fail closed if BYOND moves a field or section. Live pointer checks
  happen in `Appearances::new`, which rejects a null manager and rejects a null ID table whenever
  capacity is non-zero or the tree root is non-null, while allowing a null table for an empty tree
  with zero capacity.
- **Blank `0xFFFF` node.** Once there are more than 65,535 appearances, BYOND puts one blank node
  with ID `0xFFFF` (`UNUSED_ID`) into the tree with no ID-table entry. Code walking the tree must
  expect it and never look it up by ID, and the tree check accepts exactly one such node while
  rejecting any other node whose ID does not lead back to it. All inner child and parent walks in
  `Appearances::check` are bounded by `MAX_TREE_DEPTH` so a corrupted cycle fails instead of
  looping, and the final node's `larger` thread must be null.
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
  (unsupported build, failed recipe or layout validation, uninitialized manager or table, or failed
  pre-change tree check). Once unlinking begins, it never returns `Err`: duplicates and a failed
  post-change check become warnings, the latter telling the user to restart the world because the
  change cannot be undone.

## Applies to

- `auxtools/src/appearance_tables.rs`: `AppearanceLayout`, `resolve_and_validate`, `check_module`,
  `find`, `Appearances::new`, `Appearances::insert`, `Appearances::check`, `shown_in`,
  `bounds_order`, `equal_neighbour`, `repoint`
- `auxtools/src/registry.rs`: `resolve_with_trace`, `resolve_traced`,
  `resolve_appearance_unlink_tail`
- `auxtools/src/registry/linux.rs`: `resolve_custom`, `appearance_manager`,
  `appearance_tree_unlink`, `appearance_tree_rebalance`, and appearance layout recipes
- `auxtools/src/registry/windows.rs`: `appearance_manager`, `appearance_tree_unlink`,
  `appearance_tree_rebalance`, and appearance layout recipes
- `auxtools/examples/check_recipes.rs`: appearance layout validation
- `debug_server/src/resource_reload.rs`: `apply` (passes warnings on)
