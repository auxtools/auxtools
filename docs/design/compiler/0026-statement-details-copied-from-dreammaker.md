# Statement compilation details matched to DreamMaker

Several DM statements compile in ways the source syntax does not suggest, and several of those
details affect runtime behavior. dmasm replicates each of them so compiled procs behave like
DreamMaker's:

- **Local declarations:** After the first `for` loop with a head, label, `switch`, or `pick()` in a
  proc, DreamMaker initializes local declarations without a value to `null`. Before that point, it
  does not. A `for ()` with no head does not count.
- **Assignment operator overloads:** DreamMaker begins the body of an assignment operator overload,
  such as `operator+=`, with `. = src` at the header's line, so an overload that returns nothing
  leaves the variable unchanged.
- **`del`:** DreamMaker clears the reference before deleting the object, and deleting `src` ends
  the proc.
- **Folded `if` chains:** When an `if` chain folds, a false arm after the last live arm still
  emits its jump to the end, as if an `else` were present.
- **`switch`:** DreamMaker lists the values of each arm from last to first. A case of `-0` is
  stored as `0`, which the compiler ensures by adding `0.0` to the value.
- **`in` after an assignment:** `x = a in L` parses as `(x = a) in L`, and DreamMaker ignores the
  result of the `in` test.
- **Assignments used as values:** For a plain `=` assignment whose value is used (such as
  `return x.y = 1`), DreamMaker emits `PushTop` before the target and `SetVar` after it when the
  target is computed (its object is a stack value moved into the cache with `SetVar cache`, or the
  target is a pointer dereference). A list element uses `PushTop` and `ListSet`, and any other
  target uses `SetVarExpr`. `Compiler::emit_place` reports whether a target is computed by
  comparing the `SetVar cache` count from `Compiler::emit_ins` before and after emitting the
  target, and by treating pointer dereferences as computed.
- **Call statements:** An expression statement whose value is a proc call compiles to
  `CallStatement`. It stays `Call` in both compilers when the statement itself is parenthesized
  (`(a.g())`) or when the call's receiver is saved on the cache stack with `PushCache` and
  `PopCache` around the arguments (`l[1].g()`). The statement compiler tells the expression
  compiler that the value is discarded so the call emitter chooses `Call` or `CallStatement` while
  emitting. dmasm also emits `CallStatement` when the call is what remains of a folded `&&` or `||`
  chain (`TRUE && a.g()`), the chosen branch of a constant ternary (`TRUE ? a.g() : c`), or such a
  call inside parentheses (`TRUE && (a.g())`). DreamMaker emits `Call` for those forms, so the
  bytecode differs in that one opcode.
- **Parameter defaults:** DreamMaker reads a parameter default written without spaces as a path
  when it is a variable, or a field of a variable such as `a.b`, divided by a number, as in `a/2`.

## Applies to

- `dmasm/compiler/src/compiler.rs`: `Compiler::emit_place`, `cached_values` field
- `dmasm/compiler/src/compiler/assignment.rs`: `emit_value_assignment`
- `dmasm/compiler/src/compiler/follow.rs`: the method call arms of the chain
- `dmasm/compiler/src/compiler/procs.rs`: `clear_new_vars` in `ProcCtx` (set in
  `Compiler::emit_ins` and `emit_statement`)
- `dmasm/compiler/src/compiler/statements.rs`: overload start, folded `If`, `Switch` and `Del`
  arms, `constant_value`, `in` case and fallback arm of `emit_expr_statement_inner`, `path_division`
