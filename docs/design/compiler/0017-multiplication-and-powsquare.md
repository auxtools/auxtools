# Emitting `PowSquare` for `x ** 2` and `x * x`

DreamMaker emits `PowSquare` for `x ** 2` and for a multiplication whose operands are the same
plain variable (`x * x`). This can call `operator*` instead of `operator**`. From 516.1690 onward,
`#pragma optimize ** off` disables the square and reciprocal shortcuts on subsequent `**`
expressions, including inside the same proc and in later includes. DreamMaker expands macros in the
pragma and ignores trailing words and comments after the mode. On 516.1690, `#pragma optimize ** on`
is accepted but leaves the shortcuts disabled. From 516.1691 onward, `#pragma optimize ** on`
re-enables them. Before 516.1690, the pragma is ignored. Constant folding and `x * x` are
unaffected. The parser records the mode on the operator so an edit to the directive also changes the
parsed expressions in otherwise unchanged procs.

- A fraction never counts as a plain variable because DreamMaker does not treat two equal fractions
  as the same operand.
- When a multiplication is the left operand of another multiplication, DreamMaker emits no
  `PowSquare` for the inner one, whether parenthesized or not: `x * x * y` and `(x * x) * y` do not
  square `x`, whereas `f(x * x) * y` and `-(x * x) * y` do.

## Applies to

- `dmasm/compiler/src/compiler/binary_ops.rs`: `Pow` and `Mul` arms of `emit`, `same_variable`,
  `is_plain_variable`
- `dmasm/compiler/src/compiler.rs`: `mul_lhs` field of `Compiler`
