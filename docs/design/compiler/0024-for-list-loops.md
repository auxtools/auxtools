# Type filters and place variables in `for (x in L)` loops

DreamMaker compiles `for (x in L)` loops (including `for (x)` and `for (x as TYPE in L)`) with
iterator type filters, conditional `istype()` checks, and per-iteration assignment to any
assignable place.

## Type filters and `istype()` checks

BYOND's list iterator accepts a type filter (`mob`, `obj`, `turf`, `area`), and DreamMaker adds an
`istype()` check inside the loop when the filter cannot express the declared type alone.

- The filter comes from the `as` types on the loop, otherwise the `as` types on the variable's
  declaration, and otherwise the kind of the declared type (`/atom/movable` gives `mob` and `obj`,
  `/atom` gives all four, and non-atom types give none).
- When the filter comes from the declared type's kind, an `istype()` check also tests the declared
  type, except for exactly `/mob`, `/turf`, and `/area`, where the filter suffices. DreamMaker
  keeps the check for exactly `/obj`.
- A variable whose type path has a segment named `list` anywhere (such as `var/datum/d/list/x`) is
  a list.
- `var/list/T/x` is checked as a `T` when `T` is a type, and as a list otherwise.

## Place loop variables

DreamMaker accepts any assignable place as the loop variable, including fields, `::` statics, list
elements, `global.x`, dereferenced pointers (`*a`), and parenthesized places, while refusing
expressions it cannot assign to. On each iteration, after `IterNext`, DreamMaker re-evaluates the
place and stores the item the same way an `=` statement does (`SetVar` for a field or static,
`ListSet` for a list element), followed by `Jz` to the loop end. For example,
`for (a.y in list(5))` emits `IterNext; SetVar cache = arg(0); cache["y"]; Jz`.

The place's declared type (including `global.x` and `::x`) drives the iterator filter and
`istype()` check the same way a plain variable's declared type does. After storing the item to a
field or static (`SetVar`), DreamMaker applies the same cache rule as an `=` statement: it forgets
the cache when the stored place traverses more than one link of the chain (`for (a.n.y in l)`
followed by `world << a.n.y` reloads `a` and `a.n`), and keeps it for a single dereferenced field
(`for (*a.p in l)` followed by `world << *a.p` reads `GetVar *cache["p"]` without reloading `a`).
After storing to a list element (`ListSet`, as in `for (a.n.l[1] in l)` followed by
`world << a.n.y`), DreamMaker reuses the cache. The `istype()` check forgets the cache after
reading the place. dmasm matches these rules, applying the same cache rule as for an `=` statement.

A dereferenced list element as the loop variable (`for (*l[1] in l)`, `for (*a.l[1] in l)`) follows
the `*p[i]` exception in [pointers](0028-pointers.md): from BYOND build 516.1668, DreamMaker leaves
out the index and stores with `SetVar *cache[cache_key]`, whereas dmasm stores to the indexed
element and warns `ByondPointerIndexDropped`, matching `*p[i] = x`.

With no `in` list and no `as` type, `for (X)` loops over the world only when `X` is a variable or
a chain of `.` or `:` fields starting at a variable (such as `b`, `(b)`, `global.x`, `::x`,
`a.n.y`, `a:y`, `usr.name`, `src`, or `null`). For any other place (such as `l[1]`, `*b`, `a::s`,
`f().y`, or `a?.y`), DreamMaker emits no code at all for the loop statement, body included. Adding
an `as` type (such as `for (l[1] as anything)` or `for (*b as mob)`) restores the world loop for
those places. dmasm matches this and emits nothing for the omitted forms.

DreamMaker also accepts loop variables reached through safe access (such as `a?.y` or `l?[1]`),
but its bytecode differs from a plain safe assignment statement. For `for (a?.y in L)`, DreamMaker
emits `IterNext; GetVar a; SetCachePopJmpIfNull L1; SetVar cache["y"]; L1: Jz END`, jumping past
the store when `a` is `null` with the item still on the stack. dmasm deliberately refuses
safe-access loop variables (`?.`, `?:`, or `?[`) with an unsupported compile error rather than
reproducing this sequence.

## Applies to

- `dmasm/compiler/src/compiler/statements.rs`: `ForList` arm of `emit_statement_inner`,
  `loop_filter`, `is_list_path`, `is_var_chain`, `emit_store`
- `dmasm/compiler/src/compiler/procs.rs`: `declared_type_path`
