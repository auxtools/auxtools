# Reading static and const variables from global slots

BYOND stores every static variable and every user-defined const variable in a slot of
`global_values`, including local consts (which are stored as globals like static locals). Built-in
constants of each object, such as `type`, are declared const but are not globals because their
values differ per object. DreamMaker reads global statics and consts directly even when the source
reaches them through an object or a chain, and it declines to fold certain const reads that look
foldable.

## Which variables are globals

- Static variables and user-defined const variables are globals.
- Built-in variables of a type, such as `type`, are declared const but vary per object. They are
  never treated as globals and never folded.
- A local const is a global, like a static local. A number or text const is also folded into
  constant expressions that use it.

## Reading statics alone

- When code reads a static variable through an object, as in `obj.static_var`, DreamMaker reads the
  global directly without evaluating the object it was reached through.
- In a chain, the last `::` before any safe access that reads a static or const variable is read
  alone, and DreamMaker omits the code before it.
- When a field or a call follows that `::` static (as in `a::s.x`, `a::s.x = 1`, `a::s.g()`,
  `/datum/t::s.g()`, or `src::s.g()`), or a `::` static reached after `?.` (as in `a?.o::s.x` or
  `a?.o::s.g(x)`), DreamMaker reads the static's global onto the stack, stores it in the cache, and
  continues the chain from the cache. For a read, this is `GetVar global("s")`, `SetVar cache`, and
  `GetVar cache["x"]`. For a call, it also saves the cache around the arguments (`PushCache` before
  them, `PopCache` after) and calls through the cache, so the call goes to the object the static
  held before the arguments ran, even when an argument assigns a new object to the static. By
  contrast, a static reached with `.` (`a.s.g()`) is read inside a single chained access when the
  call instruction runs, after the arguments, so an argument that assigns the static changes which
  object is called. dmasm matches DreamMaker for both.
- Similarly, `/type::a::b` (where `b` is a static variable) reads `b`'s global slot alone without
  evaluating `/type::a`.
- A static variable of `src`'s type named alone is reached through `src` when a field or call
  follows it. DreamMaker emits `cache = src; cache = global(x); ...`.

Evaluating the object before a static read would run code that DreamMaker skips (such as a call
with side effects) and produce different bytecode.

## Unfolded const reads and variable defaults

- `&&`, `||`, and `? :` return whichever operand they choose. If that operand is a bare const read,
  DreamMaker reads the const's global instead of folding it, so `7 && CONST` reads `CONST`'s
  global.
- A const at the end of a chain, read alone, is read from its global rather than folded. Folding a
  const that DreamMaker reads from its global would produce different bytecode even though the
  value is the same.
- When dmasm drops the value SpacemanDMM folded for a later-override `type::name()` default (see
  [proc names, references, and definition order](0027-proc-names-references-and-definition-order.md)),
  any default that reads that variable with `type::var` loses its folded value too.
- Reading a non-const static with `type::var` is unaffected, because DreamMaker reads a static's
  current value at runtime.
- In a global proc, bare `vars` refers to the built-in `global.vars`, which is declared const with
  no foldable value. Rather than folding it to `null`, dmasm matches DreamMaker and reads the
  global slot directly (`GetVar global("vars")`).

## Writing a const

DreamMaker refuses assignments (including `+=`, `||=`, and the like), `++` or `--`, use as a `for`
loop variable, `&`, and `*` on a const variable with the error "cannot change constant value". The
built-in `global.vars` (including `vars` named alone in a global proc, which reads
`GetVar global("vars")`) is declared const and is refused the same way. Indexing `global.vars`
(`global.vars["gv"] = 2`) and indexing a const list (`a::cl[1] = 2`) remain allowed.

dmasm refuses the same operations on a global slot whose declaration is const: a user-defined const
(global, or declared on a type and stored in a global slot), a local const, a `var/static/const`
local, and the built-in `global.vars` (including `vars` alone in a global proc). It reports the
expression with the compile error "expected an assignable expression". The check matches the exact
slot by name and its number in the proc, so a static local and a const local with the same name in
sibling blocks of one proc still compile. Built-in consts of an object (such as `src.vars`,
`src.type`, and `world.vars`) are fields rather than global slots and are not checked by dmasm,
though DreamMaker refuses writes to them.

## Hot reload tracking

`chain_targets_in_proc` reports, for each field, index, and call at the start of a chain, what the
code reading it resolves to: the type whose static or const variable a field reads, or the proc a
call invokes. It returns none for an index, for a field of the object itself, and for any target
that is not found. Hot reload compares its results for the old and new source to find procs whose
chains now read a different global or call a different proc and therefore need recompiling.

## Applies to

- `dmasm/compiler/src/compiler/procs.rs`: `is_global_member`, `last_scoped_static`, `const_lookup`,
  `unfold_unsupported_proc_references`, `is_const_global`
- `dmasm/compiler/src/compiler/follow.rs`: the `Field` arm of the chain
- `dmasm/compiler/src/compiler.rs`: static and scope handling in `Compiler::emit_expr`,
  `chain_targets_in_proc`, `Compiler::is_writable`
- `dmasm/reload/src/reload.rs`: caller of `chain_targets_in_proc`
- `dmasm/compiler/src/compiler/fold.rs`: `constant`
- `dmasm/compiler/src/compiler/statements.rs`: the `var` statement
- `dmasm/compiler/src/compiler/chain_builder.rs`: `Field`
