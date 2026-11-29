# Compiling debugger expressions as procs

To evaluate expressions, watch expressions, and conditions in a paused frame, dmasm compiles each
expression into a small proc that runs outside the frame. The frame's locals, arguments, and `.`
are passed in as parameters, bare names must resolve as they would in the frame, and every exit
hands back any values the expression changed.

## Name resolution and globals

- In `ExprScope`, a bare name resolves to a parameter, then a `src` variable, and then a global. A
  bare call resolves to a `src` proc, then a global proc. Without a scope, other names and calls
  resolve as globals.
- BYOND declares `vars` at the root as a `const` with no value, so the compiler treats `vars` as a
  normal name (`src`'s variable, or else a global) rather than the root `const`.
- A bare name cannot distinguish a global from a type's static variable of the same name, so
  BYOND's `global.vars` list is the only exact way to reach globals (see
  [the `global.vars` table](../auxtools/0016-the-global-value-table-holds-defaults-and-the-global-var-list-stays-sorted.md)).
  That list is read-only, though its entries can be assigned. The scope passes `global.vars` in as
  a parameter (`ExprScope::globals`), named `global vars` (`GLOBALS`) by the debug server so no
  user variable can shadow it (DM identifiers cannot contain a space). A listed global is read and
  written as an entry of that parameter, and `global.vars` itself reads the parameter unless a real
  global named `vars` exists.
- A global that `global.vars` does not list, but that a hot reload recorded as added
  (`ADDED_GLOBALS`, `added_global`), is read by its slot ID instead.

## Return values and places

- Every exit returns `list(result, params...)`, which `ExprReturn` in the debug server reads so the
  caller can copy changed values back into the frame. The caller must pass parameters in the order
  the compiled proc expects.
- `End` returns `.`. When `.` is a parameter, that parameter is the frame's own `.`.
- When debugger code uses the place of `a?.b?.c ||= v` (or `&&=`) as a value, each `?.` and `?[`
  jumps to the end and leaves a place on the stack rather than a value (`safe_place`).

## Applies to

- `dmasm/compiler/src/compiler.rs`: `ExprScope`, `ExprGlobal`, `emit_global_by_name`, exit
  rewriting in `compile_statements`, `safe_place` field
- `dmasm/compiler/src/compiler/follow.rs`: `Global` arm
- `dmasm/compiler/src/compiler/procs.rs`: `vars` check in `const_lookup`
- `debug_server/src/server/eval.rs`: `ExprReturn`, `GLOBALS`, `compile_and_run_expr`
- `debug_server/src/hot_reload.rs`: `ADDED_GLOBALS`, `added_global`
