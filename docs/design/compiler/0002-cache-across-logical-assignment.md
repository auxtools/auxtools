# Saving the cache across `||=` and `&&=` values

`place ||= value` and `place &&= value` read and test the place, evaluate the value, and then write
the place. When the place is a field or a list element, the test leaves its object in the cache,
which evaluating the value can overwrite before the write runs. DreamMaker decides from the source,
before constant folding, whether to save the cache across the value, so a subexpression removed by
folding still counts.

## Plain chains

dmasm saves the cache (`PushCache` and `PopCache`) in the same cases DreamMaker does, and for a
list element also saves the key (`PushCacheKey` and `PopCacheKey`) when the value changes it. The
cache is saved when the value contains a global call, a list index, or a field access or receiver
call through the cache. A `::` static read counts, whereas static and const reads through `.` and
`global.x` do not. The cache is also saved in these cases when the place is a `::` static changed
in place whose expression before `::` DreamMaker evaluates into the cache (under "Changing statics"
in [reading static and const variables from global slots](0004-statics-and-consts-are-read-from-global-slots.md)).

The place is emitted again for the write unless it was already in the cache before the test, and
the value does not reuse field chains the test loaded. The test and the write read the place the
same way (including the separate cache rule for `src.x` and bare `x` in
[tracking the cache register as DreamMaker does](0001-track-the-cache-as-dreammaker-does.md)).

On 516.1691, DreamMaker wraps the test read of `||=` and `&&=` in `PushCache` and `PopCache` even
when the place loads its own receiver into the cache (`wraps_loaded_logical_test_cache`), restoring
whatever object the cache previously held (often `null`) while still treating the left-hand
receiver as cached. When the right-hand side accesses that same receiver (including in a call
argument, method call, text embed, or `::` access, as in `x ||= y`, `src.x &&= src.y`,
`a.x ||= a.y`, or `a.x ||= f(a.y)`), DreamMaker can read `null` or the wrong receiver. Mixed `src.`
and bare accesses (`src.x ||= y`, `x ||= src.y`) and different receivers (`a.x ||= b.y`) reload the
right-hand receiver and are unaffected. dmasm deliberately preserves the receiver rather than
reproducing this corruption, and warns `ByondLogicalAssignmentReceiver` for affected forms when
targeting 516.1691.

From 516.1692 onward, DreamMaker wraps the test read in `PushCache` and `PopCache` only when the
place already reads from the cache (such as `a.g().x`, `a.l[1]`, `l[1]`, `a.o::sv`, or safe
chains), not when it loads a receiver into the cache (`a.x`, `src.x`, `x`, `*a.v`). On 516.1692
only (`omits_builtin_logical_rhs_cache_save`), DreamMaker also omits `PushCache` and `PopCache`
around the right-hand side when the left-hand side is a single-step engine built-in variable (such
as `p.name`, `p.tag`, `world.name`, `l.len`, or bare `name`, not user-declared or `stddef.dm`
variables) or when the right-hand side is only a single-step engine built-in read on the same
cached receiver (`src.ax ||= src.icon_state`). When a built-in left-hand side's receiver was
already in the cache before the assignment and the right-hand side changes the cache (for example
`p.name = ""; p.name ||= b.val` with custom `val`), DreamMaker 516.1692 reuses the cache for the
write and writes to what the right-hand side left in the cache instead. dmasm omits the save on
516.1692 only where it is harmless and otherwise saves and restores the cache while warning
`ByondLogicalAssignmentReceiver`. From 516.1693 onward, DreamMaker preserves the receiver on
cached built-in logical assignments, so dmasm saves and restores the cache without warning. Safe
chains on built-in variables (such as `p?.name ||= b.val`) are fixed from 516.1692 onward and save
and restore the cache normally.

## Safe chains

Before 516.1691, on a safe chain such as `a?.b.c ||= v`, DreamMaker saves the cache across the value
in the same cases as on plain chains, then rewrites the place through the whole chain from the saved
cache (which holds the object the test read), so `a?.b.c ||= x.c` writes `a.b.b.c` or fails on
`null`.

For those builds, dmasm diverges on purpose: it saves the cache (and the key if the value changes
it), writes only the last variable from the saved cache (the one the test read), and warns
`ByondSafeLogicalWrite`. Code that relies on DreamMaker's `a.b.b.c` write behaves differently under
dmasm. From 516.1691 onward, DreamMaker restores the saved safe receiver early and writes the tested
target (`a.b.c`), matching dmasm (see
[cache use and typing in `?.` and `?:` chains](0003-safe-navigation-chains.md)).

On 516.1673–516.1691 (`omits_safe_builtin_logical_rhs_cache_save`), for a direct `?.` logical
assignment to an engine built-in variable (such as `p?.name ||= b.val`, `p?.name &&= b.val`, or
`world?.name ||= b.val`, not custom or `stddef.dm` variables), DreamMaker omits `PushCache` and
`PopCache` around the right-hand side. When the right-hand side changes the cache to another
receiver, DreamMaker writes to what the right-hand side left in the cache instead of the tested
receiver. Earlier builds drop the `null` checks instead (reported as `ByondSafeLogicalAssign`), and
516.1692 onward saves and restores the cache. dmasm preserves the receiver and warns
`ByondSafeLogicalWrite` on 516.1673–516.1691 when the right-hand side overwrites it.

## Applies to

- `dmasm/compiler/src/compiler/assignment.rs`: `emit_value_assignment`
- `dmasm/compiler/src/compiler/statements.rs`: `keep_cache_across_value`, `keep_logical_rhs_cache`,
  `is_engine_builtin_field`, `safe_builtin_receiver`, `warn_safe_builtin_logical_write`,
  `saves_logical_test_cache`, `emit_logical_test_get`, `emit_logical_rhs`, `keep_tested_place`,
  `emit_safe_chain_write`, `emit_safe_logical_assign`, and the `||=` and `&&=` arm of
  `emit_expr_statement_inner`
- `dmasm/compiler/src/compiler/procs.rs`: `VisitingOrder::declared_in_code`, `same_runtime_cache`,
  `check_stale_cache`
- `dmasm/compiler/src/compiler.rs`: `global_field` flag on `Compiler`
- `dmasm/compiler/src/compiler/known_bugs.rs`: `safe_logical_write`
- `dmasm/compiler/src/target.rs`: `restores_safe_receivers`, `has_stale_logical_test_cache`,
  `wraps_loaded_logical_test_cache`, `omits_safe_builtin_logical_rhs_cache_save`,
  `omits_builtin_logical_rhs_cache_save`
