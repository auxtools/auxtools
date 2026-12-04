# Compiling `&` and `*` pointers

dmasm compiles `&` and `*` to match the target BYOND build, with two deliberate exceptions: on
builds before 516.1668 it applies unary operators inside `*(...)` (including `*(&x)`), and from
516.1668 onward it keeps the index on `*p[i]`. For `*` applied to a safe navigation chain, see
[cache use and typing in `?.` and `?:` chains](0003-safe-navigation-chains.md).

## Parentheses and fields

- `&(x)` compiles as `&x`, and `*(p)` compiles as `*p`.
- Before BYOND build 516.1668, DreamMaker drops every unary operator inside a parenthesized `*`
  operand: `*(&x)` compiles as `*x` (dereferencing `x`'s value and failing with `"bad pointer"`
  unless `x` holds a pointer), and `*(p++)`, `*(++p)`, `*(-p)`, and `*(*p++)` all read `*p`. From
  516.1668 onward, DreamMaker applies the inner operators. dmasm applies them on every build,
  warning `ByondDerefOfReference` for `*(&x)` before 516.1668 and staying silent for the other
  parenthesized forms.
- For `&t.v` and `*t.v` (including longer chains such as `*a.o.v` and bare `*v` in a type's proc),
  DreamMaker evaluates the receiver into the cache and applies `&` or `*` to the final field only
  (`cache = t; &cache["v"]` and `cache = t; *cache["v"]`).
- Dereferencing a value on the stack, or a variable that cannot be written (such as the `&x` in
  `*(&x)`), first stores it in the cache key and reads through the cache key.

## Scoped statics

For `*X::s` (where `s` is a static variable reached with `::`, such as `*a::s`, `*a.o::s`,
`*/datum/w::s`, or `*mk()::s`), compilation follows the target BYOND build:

- From BYOND build 516.1668, DreamMaker reads the static as a value, stores it in `cache_key`, and
  dereferences through `cache_key` (`GetVar global("s"); SetVar cache_key; GetVar *cache_key`, with
  the same `cache_key` form for `=`, `+=`, and `++`).
- Before 516.1668, DreamMaker evaluates the expression before `::` into the cache first
  (`GetVar arg(0); SetVar cache; GetVar *global("s")`), following the rule under "Changing statics"
  in [reading static and const variables from global slots](0004-statics-and-consts-are-read-from-global-slots.md).

DreamMaker refuses `*a::s += 1` and `(*a::s)++` before 516.1668 (`"bad variable"`) and refuses
`*a::s = 1` in 516.1668–516.1672 (`"missing expression"`).

## List elements

An evaluated list element (`EvalKind::ListRef`) puts the index on top of the stack and the list
beneath it. Code consuming `EvalKind::ListRef` depends on this stack order.

From BYOND build 516.1668, DreamMaker leaves out the index of a `*p[i]` read in the same way as a
write. dmasm keeps the index and warns `ByondPointerIndexDropped`.

## Applies to

- `dmasm/compiler/src/compiler.rs`: `EvalKind::ListRef`, `is_variable`, and the parenthesis case in
  `Compiler::emit_expr`
- `dmasm/compiler/src/compiler/follow.rs`: `rewrites_scoped_static`, `scoped_static_receiver`
- `dmasm/compiler/src/compiler/unary.rs`: `emit_single`, `at_last_field`, `is_dereference`,
  `warn_made_pointer`
- `dmasm/compiler/src/target.rs`: `derefs_made_pointer`, `drops_pointer_index`,
  `derefs_scoped_static_value`
