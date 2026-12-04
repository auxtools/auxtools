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

## Image `vars` on BYOND 516.1665–516.1668

On BYOND 516.1665–516.1668 (Linux and Windows), the `vars` list of every `/image` and
`/mutable_appearance` (`ValueTag::ImageVars`) has 60 built-in entries including `"pixloc"`, and
reading `pixloc` raises `undefined variable /var/pixloc`. Builds 516.1664 and 516.1669 list 59
built-in entries without `"pixloc"`. On an image subtype, BYOND lists variables declared by world
code first, with ancestors' variables before the subtype's, followed by the built-in names.

From auxtools' calls on 516.1665–516.1668, counting an `ImageVars` list, reading an entry by
position, and calling `Copy` or `Find` on it all fail. Counting fails because BYOND first converts
an `ImageVars` list into an ordinary temporary list of names and values, and that conversion raises
on `pixloc`. When those calls fail, BYOND leaves the image allocated without reusing its ID and
occasionally writes a bare `BUG: Call stack:` line to the world log. Reading the image's variables
by name works for 59 of the 60 built-in names (only `pixloc` fails), and reading `vars` by key works
too, with no leaked image and no `BUG:` lines. Through BYOND's functions, only the list of names
cannot be obtained. DM code in the world can still count, index, and copy `img.vars`, though an
evaluated or watched expression in the debugger that counts an image's `vars` list can still
occasionally log `BUG: Bad ref` and `BUG: Call stack:` lines in BYOND.

On 516.1665–516.1668, auxtools therefore never counts or reads an `ImageVars` list by position. It
builds the name list in BYOND's order from the variables declared on the image's type (in the order
of the type's variable table) followed by a fixed table of the 60 built-in names these builds list,
and reads each variable by name. Unreadable variables (`pixloc` on these builds) display a fixed
message, and setting or adding a data breakpoint on an `ImageVars` entry by position is refused
with a fixed message while setting the image's variable itself works normally.

## Applies to

- `debug_server/src/server/values.rs`: `primitive_fields`, `is_object`, the `alist` branch of the
  list reader, `image_listed_by_name`, `image_var_names`, `BUILDS_WHERE_IMAGE_VARS_NAME_PIXLOC`,
  `IMAGE_BUILTIN_VARS_NAMING_PIXLOC`
- `debug_server/src/server/render.rs`: `object_values`, `render`
- `tests/dap_test/src/groups/variables.rs`: `BUILDS_WITH_UNREADABLE_IMAGE_VARS`
