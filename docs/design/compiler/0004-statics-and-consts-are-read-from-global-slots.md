# Reading static and const variables from global slots

BYOND stores every static variable and every user-defined const variable (local consts included) in
a slot of `global_values`. Built-in consts of an object, such as `type`, differ per object and are
never globals or folded, while a number or text local const is also folded into constant
expressions.

## Reading statics

- Reading a static variable through an object (`obj.static_var`) reads its global slot directly
  without evaluating the object expression at all, so neither DreamMaker nor dmasm runs code in it
  (such as a call with side effects).
- In a chain, the last `::` before any safe access that reads a static or const variable is read
  alone, and DreamMaker omits the code before it. For example, `/type::a::b` (with `b` static)
  reads `b`'s slot without evaluating `/type::a`.
- When a field or call follows a `::` static (including after `?.`, as in `a::s.g()`), DreamMaker
  reads the static into the cache and continues from it. For a call, it saves the cache around the
  arguments so the call goes to the object the static held before the arguments ran, even if an
  argument assigns to the static. A static reached with `.` (`a.s.g()`) is read when the call
  instruction runs, after the arguments, so such an assignment changes which object is called.
  dmasm matches both.
- A static variable of `src`'s type named alone, followed by a field or call, is reached through
  `src`: `cache = src; cache = global(x); ...`.
- Unlike a plain read, `initial()` and `issaved()` on a non-safe `::` static (such as
  `initial(a.o::n)` or `issaved(a::n)`) first evaluate the expression before `::` into the cache.
  When a call precedes `::` (`initial(mk()::n)`, `issaved(mk()::n)`), the static is resolved
  through the call's declared return type (`global("n")`). For `::` statics inside safe chains, see
  [cache use and typing in `?.` and `?:` chains](0003-safe-navigation-chains.md).

## Changing statics

When a `::` static variable itself is changed in place (with prefix or postfix `++` or `--`, `&`, or
any assignment operator other than `=`), DreamMaker first evaluates the expression before the last
`::`, stores its value in the cache, and then operates on the static's global slot. Any call in that
expression therefore runs, and DreamMaker performs this evaluation even when the expression is a
plain variable or a type path. After a `?.`, the evaluated expression is the part between the `?.`
and the `::`, starting from the object that `?.` tested. Plain `=` and `del` skip the expression the
same way a read does. Before BYOND build 516.1668, dereferencing a `::` static with `*` evaluates
the expression before `::` the same way (see [compiling `&` and `*` pointers](0028-pointers.md) for
the 516.1668 change).

For a non-static `::` variable, in-place updates (`++`, `--`, augmented assignments, `||=`, `&&=`,
and `:=`) modify the receiver's own variable (`Inc cache["v"]`, `AssignInto cache["v"]`, and the
like) whether written on a variable, after `.`, through `?.`, after a `::` static (`a::s::v++`
loads `global("s")` into the cache first), or after a type path (`/datum/w::v++` loads `/datum/w`
into the cache first), even though a plain read (`a::v`, `/datum/w::v`) returns its declared default
value. dmasm reproduces this behavior and warns with `ByondScopedVariableUpdate` for every such
update. For `:=` through `?.` (`a?.o::v := 1`), DreamMaker also restores the cache to an earlier
object and writes `a.v`, while dmasm writes the target in the source (`a.o.v`) and additionally
warns with `ByondSafeAssignIntoTarget` (see
[cache use and typing in `?.` and `?:` chains](0003-safe-navigation-chains.md)). Both DreamMaker and
dmasm refuse plain `=` (`a::v = 1`, `a?.o::v = 1`) on a non-static `::` variable.

## Unfolded const reads and defaults

- A bare const chosen by `&&`, `||`, or `? :` is read from its global slot (`7 && CONST` reads
  `CONST`), and a const read alone at the end of a chain is read from its global rather than
  folded. Folding either would change the bytecode.
- When dmasm drops SpacemanDMM's folded value for a later-override `type::name()` default (see
  [proc names, references, and definition order](0027-proc-names-references-and-definition-order.md)),
  any default reading that variable with `type::var` loses its folded value too. A non-const static
  read with `type::var` is unaffected because DreamMaker reads it at runtime.
- In a global proc, bare `vars` is the built-in `global.vars`, which is declared const with no
  foldable value. Matching DreamMaker, dmasm reads its global slot (`GetVar global("vars")`) rather
  than folding it to `null`.

## Writing a const

DreamMaker refuses any assignment operator, `++` and `--`, use as a `for` loop variable, `&`, and
`*` on a const variable or on `global.vars` (including bare `vars` in a global proc). Indexing
remains allowed (`global.vars["gv"] = 2`, `a::cl[1] = 2`).

dmasm refuses the same operations on any global slot whose declaration is const (a user const on a
type or global, a local const, a `var/static/const` local, and `global.vars`), reporting "expected
an assignable expression". The check matches the exact slot by name and its number in the proc, so
a static local and a const local with the same name in sibling blocks both compile.

An object's built-in consts are fields rather than global slots, and writes to them report
`CompileError::ConstantWrite` instead of "expected an assignable expression". DreamMaker refuses the
same write operations on `type`, `parent_type`, and `vars` regardless of object type, both through
`.`, `:`, `?.`, and `?:` and when named bare in a type's proc. dmasm refuses writes to any field
that `/datum` declares as a built-in const, checking by name because no type can declare another
variable with any of those names. Indexing such a field (`a.vars["x"] = 1`) and writing a field of
it (`a.vars.len = 0`) remain allowed.

dmasm also refuses writes to a field whose declaration on the receiver's declared type is a built-in
const, provided the receiver has a declared type and the field does not immediately follow a list
index. This covers the seven `/callee` variables declared const in SpacemanDMM's built-ins (`name`,
`line`, `file`, `desc`, `category`, `caller`, and `type`). DreamMaker 516.1689 refuses writes to
those seven through `callee`, `caller`, or a `var/callee` variable (including `++`, `?.`, and `:`,
such as `callee:name = 1`), while allowing writes to `args`, `src`, `proc`, and `usr`. DreamMaker
515.1637 has no `/callee` type and refuses `callee`, `caller`, and `var/callee` as undefined. The
declaration check skips untyped receivers because DreamMaker builds `u:name = 1` and `u:line = 1` on
an untyped `var/u` (and refuses `u:proc` as undefined), meaning its untyped `:` search does not
reach `/callee`. Since `/callee` is a late built-in type, dmasm's untyped search can end there, so
checking untyped receivers by declaration would reject valid code. Writes such as `u:type = 1` are
still refused by the `/datum` name check. In-place writes through a non-static `::` variable,
including after `?.` (such as `a::type++`, `a?.o::type := 1`, and `callee::name++`), are refused
the same way under both checks, matching DreamMaker 516.1689. Both built-in const checks also apply
to debugger expressions, refusing writes such as `a.type = 1`, `callee.name = 1`, and
`callee:name = 1` at compile time.

DreamMaker 515.1637 and 516.1689 also refuse writes in proc code to 22 built-in variables of
`/world` and 14 of `/client` with "cannot change constant value", though several of them (such as
`view`, `icon_size`, and `turf` on `/world`) can still be set in a `/world` definition.
SpacemanDMM's built-ins do not declare those variables const, so dmasm still compiles those writes.

## Applies to

- `dmasm/compiler/src/compiler/builtin_procs.rs`: `initial_static_field` and the `initial()` and
  `issaved()` arms of `emit_code`
- `dmasm/compiler/src/compiler/procs.rs`: `is_global_member`, `last_scoped_static`, `const_lookup`,
  `unfold_unsupported_proc_references`, `is_const_global`, `is_builtin_const_var`, `field_of`
- `dmasm/compiler/src/compiler/follow.rs`: the `Field` and `StaticField` arms of the chain,
  `rewrites_scoped_static`, `scoped_static_receiver`, `updates_scoped_variable`,
  `warn_scoped_variable_update`
- `dmasm/compiler/src/compiler.rs`: static and scope handling in `Compiler::emit_expr`,
  `Compiler::is_writable`, `Compiler::writable_field`
- `dmasm/compiler/src/compiler/fold.rs`: `constant`
- `dmasm/compiler/src/compiler/statements.rs`: the `var` statement, `emit_safe_chain_write`,
  `check_written_fields`, `scoped_constant`
- `dmasm/compiler/src/compiler/chain_builder.rs`: `Field`
