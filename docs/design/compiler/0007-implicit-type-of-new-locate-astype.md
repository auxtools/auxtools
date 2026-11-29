# Implicit types for `new`, `locate()`, and `astype()`

A bare `new`, a `locate()` with no type, and a one-argument `astype(x)` take the type of the
variable they are assigned to, and DreamMaker rejects them when it finds no type. dmasm replicates
DreamMaker's typing rules, except that debugger expressions do not reject an untyped destination:

- DreamMaker applies the destination's type to every such term anywhere in the assignment's value,
  including nested operands and arguments. A nested assignment supplies its own destination's type.
- For a list-element assignment, the type is the holder's declared type. A list declared `/list`
  gives `/list`, and `args` counts as `/list`.
- DreamMaker types a variable read through a proc's return value, but not the return value itself,
  so `astype(make())` is an error.
- A call after the place's last safe access leaves the place untyped: `make().child = new` is an
  error, whereas `make()?.child = new` creates `child`'s declared type.
- Before BYOND build 516.1673, DreamMaker rejects these terms as the value of `||=` or `&&=`
  through `?.`, and from 516.1673 onward it types them as usual. This check reuses
  `keeps_safe_logical_null_tests`, a predicate named for another change at the same build.

## Applies to

- `dmasm/compiler/src/compiler.rs`: `implicit_type` field, `assignment_destination`,
  `destination_type`, `place_type_name`, `implied_type`
- `dmasm/compiler/src/compiler/procs.rs`: `expr_type`, `place_typed`
- `dmasm/compiler/src/target.rs`: `keeps_safe_logical_null_tests`
