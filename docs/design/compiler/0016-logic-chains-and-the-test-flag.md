# Compiling `&&` and `||` chains and conditions around the test flag

BYOND maintains a test flag that comparisons and `Test` set and conditional jumps read. Some
instructions leave their result in the test flag, while others leave a value that must be fetched
with `GetFlag` or checked with `Test`. Because DreamMaker chooses between these forms based on the
source shape, the same runtime value can be tested in two different ways.

DreamMaker flattens `&&` and `||` chains such as `a || b || c` so that every operand jumps directly
to the end of the chain. Flattening looks through parentheses, so `(a || b) || (c || d)` compiles
as a single chain.

Comparisons with `==` and `in`, as well as `is*()` checks, set the test flag directly and return a
flag result (`EvalKind::Flag`), which conditions (`if`, loops) and `?:` branch on directly instead
of fetching the flag into a value and testing it again. A logic chain that folds down to a
comparison still fetches the flag with `GetFlag` and tests it again with `Test`. In `fold.rs`,
`is_logic` looks through parentheses to recognize logic chains and stop a folded chain from using
the flag directly. Folding a logic chain therefore changes the bytecode shape without changing the
value.

For an expression statement whose result is only in the test flag (`in`, `is*()` tests,
one-argument `statpanel()`, `step()`, and the other movement procs), dmasm drops `GetFlag; Pop` in
every form: bare (`a in b`), parenthesized (`(a in b)`), as what remains of a folded chain
(`TRUE && (a in b)`), and as the chosen branch of a constant ternary (`TRUE ? (a in b) : c`).
DreamMaker drops the pair only for the bare form and keeps it in the other three. Because
`GetFlag; Pop` only pushes the flag and discards it, this difference does not change what the
statement does. After `==` and `cmptext()`, whose code ends in `Pop` before the flag is read, both
dmasm and DreamMaker keep `GetFlag; Pop` (`Teq; Pop; GetFlag; Pop` for `a == b`).

## Applies to

- `dmasm/compiler/src/compiler.rs`: `EvalKind::Flag`
- `dmasm/compiler/src/compiler/binary_ops.rs`: `&&` and `||` arm of `emit`, `flatten`
- `dmasm/compiler/src/compiler/fold.rs`: `is_logic`
- `dmasm/compiler/src/compiler/statements.rs`: `emit_condition`
- `dmasm/compiler/src/compiler/ternary.rs`: `emit`
