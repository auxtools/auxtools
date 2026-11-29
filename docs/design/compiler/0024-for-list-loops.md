# Filtering `for (x in L)` loops by `as` types and declared types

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

## Applies to

- `dmasm/compiler/src/compiler/statements.rs`: `ForList` arm of `emit_statement_inner`,
  `loop_filter`, `is_list_path`
