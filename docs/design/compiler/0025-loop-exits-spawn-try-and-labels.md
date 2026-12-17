# Loop exits across `spawn`, `try`, and labels

`break` and `continue` follow DreamMaker's rules when crossing a `spawn` block, a `try` block, or a
label.

- A `spawn` block compiles inline (`Spawn` jumps over it, and the block ends with `End`). For
  compilation, the spawned code stays inside its enclosing loops, so `break` and `continue` inside
  it compile as jumps into the enclosing loop.
- Before 516.1690, DreamMaker drops the counted loop's range on a labeled `continue` to an inner
  `do` loop, and DreamDaemon can reuse an inner list iterator after a catch. Neither bug occurs from
  516.1690 onward. On 516.1690, DreamMaker rejects `continue LABEL` for `for` and `while` loops,
  even from inside the target loop itself, while accepting labeled `do` loops and labeled `break`.
  From 516.1691 onward, `continue LABEL` works for all `for` loops (including `for ()` and
  `for (;;)`), but DreamMaker still rejects it for `while` loops. dmasm warns on the rejected
  targets and keeps the jump to the intended loop so a reload can still run it.
- Deliberate limit: the known-bug walk (`Walk::block`) clears its loop stack inside a `spawn` block
  because the spawned code runs after the surrounding loops have moved on. As a result, it does not
  warn about a `continue` to a labeled loop or nested list loops across `try` when the loop is
  outside the `spawn` and the statement is inside. Whether BYOND's loop bugs happen in a spawned
  thread is unknown, so a real case there goes unwarned.
- Inside a `try` block, `break` compiles to `Catch` and `continue` to `TryJmp` instead of `Jmp` and
  `JmpLoop`, regardless of where the loop sits relative to the `try`.
- A label on a loop names the loop, but `break name` leaves the labeled block itself and drops the
  loop's iterator on the way out.

## Applies to

- `dmasm/compiler/src/compiler/statements.rs`: `Break`, `Continue`, `Spawn`, and `Label` arms of
  `emit_statement_inner`
- `dmasm/compiler/src/compiler/known_bugs.rs`: `Walk::block`
