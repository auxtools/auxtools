# Type filters and place variables in `for (x in L)` loops

DreamMaker compiles `for (x in L)` loops with iterator type filters, conditional `istype()` checks,
and per-iteration stores to any assignable place.

## Type filters and `istype()` checks

BYOND's list iterator accepts a type filter (`mob`, `obj`, `turf`, `area`), and DreamMaker adds an
`istype()` check inside the loop when the filter cannot express the declared type alone.

- The filter comes from the loop's `as` types, else the variable's `as` types, else the declared
  type's kind (`/atom/movable` gives `mob` and `obj`, `/atom` gives all four, and non-atom types
  give none).
- When the filter comes from the declared type's kind, an `istype()` check also tests the declared
  type, except for `/mob`, `/turf`, and `/area` (DreamMaker keeps the check for `/obj`).
- A variable whose type path has a `list` segment anywhere (`var/datum/d/list/x`) is a list.
- `var/list/T/x` is checked as a `T` when `T` is a type, and as a list otherwise.

## Place loop variables

DreamMaker accepts any assignable place (fields, `::` statics, list elements, `global.x`, `*a`, and
parenthesized places) as a loop variable, storing each item with the `=` store and cache rules and
using the place's declared type for the filter and `istype()` check. It also accepts `null` and
`(null)` (see [null as a variable](0029-null-is-a-var.md)), which dmasm allows only as a loop
variable while refusing direct assignments and updates (`null = x`, `null += 1`, `null++`).
Dereferenced list elements (`*l[1]`, `*a.l[1]`) follow the `*p[i]` exception in
[pointers](0028-pointers.md), storing to the indexed element and warning `ByondPointerIndexDropped`.

With no `in` list and no `as` type, `for (X)` loops over the world only when `X` is a variable or a
`.` or `:` field chain starting at a variable (`b`, `(b)`, `global.x`, `::x`, `a.n.y`, `a:y`,
`usr.name`, `src`, `null`). For any other place (`l[1]`, `*b`, `a::s`, `f().y`, `a?.y`), DreamMaker
and dmasm emit no code at all, body included, unless an `as` type restores the world loop
(`for (l[1] as anything)`, `for (*b as mob)`).

dmasm deliberately refuses safe-access loop variables (`?.`, `?:`, or `?[`) with an unsupported
compile error, because DreamMaker skips the store on a `null` receiver while leaving the item on the
stack rather than emitting a plain safe assignment.

## Applies to

- `dmasm/compiler/src/compiler/statements.rs`: `ForList` arm of `emit_statement_inner`,
  `loop_filter`, `is_list_path`, `is_var_chain`, `emit_store`, `loop_var`
- `dmasm/compiler/src/compiler/procs.rs`: `declared_type_path`
