# Showing values without a `vars` list

On BYOND 516, `vector`, `pixloc`, `callee`, and `savefile` have no `vars` list, so their fields
are hardcoded in `primitive_fields`. A `callee`'s fields can be read only while its proc runs.

BYOND does not reference-count a `savefile`'s `vars` list and reports "Bad ref" when it is
released, so that list must never be read and kept. Code listing an object's variables must check
`primitive_fields` before reading `vars` (`is_object` short-circuits on `primitive_fields`).
Reading `vars` on a typepath returns a value, not a list, so a value counts as an object only if it
has primitive fields or its `vars` is a list. `global` (the world value with ID `1`) also counts.

In an `alist`, numbers are keys, so entries are read as key and value pairs and their expressions
index by key only, never by position.

## Applies to

- `debug_server/src/server/values.rs`: `primitive_fields`, `is_object`, the `alist` branch of the
  list reader
