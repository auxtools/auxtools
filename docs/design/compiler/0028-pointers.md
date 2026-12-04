# Compiling `&` and `*` pointers like DreamMaker 516.1668

dmasm compiles `&` and `*` as DreamMaker 516.1668 does on every target build, except that it keeps
the index on `*p[i]` reads.

## Parentheses and fields

- `&(x)` compiles as `&x`, and `*(p)` compiles as `*p`.
- From BYOND build 516.1668, `*(&x)` reads `x`. Earlier builds compile it as `*x`, dereferencing
  `x`'s value and failing with `"bad pointer"` unless `x` holds a pointer. dmasm reads `x` on every
  build and warns `ByondDerefOfReference` on builds before 516.1668.
- For `&t.v` and `*t.v` (including longer chains such as `*a.o.v` and bare `*v` in a type's proc),
  DreamMaker evaluates the receiver into the cache and applies `&` or `*` to the final field only
  (`cache = t; &cache["v"]` and `cache = t; *cache["v"]`).
- Dereferencing a value on the stack, or a variable that cannot be written (such as the `&x` in
  `*(&x)`), first stores it in the cache key and reads through the cache key.

## List elements

An evaluated list element (`EvalKind::ListRef`) puts the index on top of the stack and the list
beneath it. Code consuming `EvalKind::ListRef` depends on this stack order.

From BYOND build 516.1668, DreamMaker leaves out the index of a `*p[i]` read in the same way as a
write. dmasm keeps the index and warns `ByondPointerIndexDropped`.

## Applies to

- `dmasm/compiler/src/compiler.rs`: `EvalKind::ListRef`, `is_variable`, and the parenthesis case in
  `Compiler::emit_expr`
- `dmasm/compiler/src/compiler/unary.rs`: `emit_single`, `at_last_field`, `is_dereference`,
  `warn_made_pointer`
- `dmasm/compiler/src/target.rs`: `derefs_made_pointer`, `drops_pointer_index`
