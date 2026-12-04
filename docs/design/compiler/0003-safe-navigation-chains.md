# Cache use and typing in `?.` and `?:` chains

A safe access (`a?.b` or `a?:b`) tests its object for `null` and skips the rest of the expression
when it is `null`. DreamMaker compiles safe chains with the following cache and typing rules, which
dmasm matches:

- Each `?.` starts a new chain from the cache.
- DreamMaker ignores the declared type before `?:`. The field or call after `?:`, and every segment
  of a safe write starting with `?:`, is looked up untyped using the `x:name` rules in
  [chain lookup of variables and procs](0006-chain-lookup-of-vars-and-procs.md).
- When a safe chain reaches a static variable through `::`, DreamMaker reads that static alone and
  omits the code between the `?.` and the `::`, for both reads and writes through the chain. The
  exception is changing the static itself in place, described under "Changing statics" in
  [reading static and const variables from global slots](0004-statics-and-consts-are-read-from-global-slots.md).
- On an in-place change of a `::` static after `?.` (such as `a?.o::n += b.x`), DreamMaker evaluates
  the code between `?.` and `::` after the value, from whatever the value left in the cache (`b.o`).
  dmasm diverges by restoring the cache first so it evaluates `a.o`, and warns
  `ByondSafeChainReceiver`. When the static is read alone, nothing after the value reads the cache,
  and neither compiler restores it.
- From BYOND build 516.1685, `a?.L[k] += v` restores the cache after the right-hand side. Earlier
  builds read the list from whatever the right-hand side left in the cache. dmasm follows the
  target build.

## Dereferencing a safe chain

When `*` applies to a safe chain (`*a?.v`, `*a?.o.v`, `*a?.l[1]`), DreamMaker places the dereference
inside the `null` skip, so a `null` receiver yields `null` on a read and skips writes (`=`, `+=`,
`++`, `--`, `||=`, `&&=`, and bare statements such as `*a?.v;`) rather than raising `"bad pointer"`.
Any unary operator outside the dereference (`-*a?.v`, `-*a?.g()`) runs after the chain.

- **Value-used `||=` and `&&=`:** Value forms (`var/r = (*a?.v ||= 2)`, `if(*a?.v ||= 2)`,
  `return (*a?.o.v ||= 2)`, `return (*a?.sv ||= 2)`) dereference the target (`GetVar *cache["v"] ...
  SetVarExpr *cache["v"]`). For a chain of more than one field, the write reloads the whole chain
  (`SetVarExpr cache = cache["o"]; *cache["v"]`).
- **Chain ending in a call:** From BYOND build 516.1668, `*` on a safe chain ending in a call
  (`*a?.g()`, `*a?.o.g()`, `*a?.o?.g()`, `*a?.g()?.g()`, `-*a?.g()`, `*a.o?.g()`, `*src?.g()`, as
  well as `*a?.g() = 1` and `*a?.g() += 1`) runs the call, restores the cache, stores the result in
  `cache_key`, and dereferences `cache_key` before the end label (`Call ...; PopCache; SetVar
  cache_key; GetVar *cache_key; L0:`). DreamMaker before 516.1668 refuses these forms.
- **Increment and decrement under `*`:** From BYOND build 516.1668, forms such as `*a?.v++`,
  `*a?.o.v++`, `*a.o?.v--`, `*a?.o::sv++`, `*a?.sv++`, `*a?.l[1]++`, `*l?[1]++`, `*a?[1]++`,
  `*++a?.v`, `*--a?.v`, `*(a?.v++)`, and `*(a?.o.v--)` increment or decrement inside the `null`
  skip, restore the cache, and dereference the result through `cache_key`. For a bare statement
  `*a?.v++;`, dmasm places `Pop` after the end label where DreamMaker places it before, and uses
  `SetCacheJmpIfNull` where DreamMaker uses `SetCachePopJmpIfNull` (bytecode only). Before 516.1668,
  the operator is omitted (see [compiling `&` and `*` pointers](0028-pointers.md)).

Cache restoration (`PopCache`) and target encoding change at BYOND build 516.1668, and dmasm matches
the target build:

- **Plain-field last segment:** From 516.1668, the cache is restored after the dereferencing
  instruction (`PushCache; GetVar *cache["v"]; PopCache`). Before 516.1668, it is restored before
  the dereference (`PushCache; PopCache; GetVar *cache["v"]`), except for plain `=`, which restores
  after the write on every build. A value-used `=` (`var/r = (*a?.v = 2)`) emits `PushTop` then
  `SetVar *cache["v"]`.
- **List element:** Plain `=` restores the cache after the write on every build (from 516.1668 as
  `GetVar cache["l"]; PushInt 1; ListGet; SetVar cache_key; SetVar *cache_key; PopCache`, and before
  516.1668 as `SetVar cache_key; SetVar cache; SetVar *cache[cache_key]; PopCache`), and a
  value-used `=` emits `PushTop` first. Reads, `+=`, `||=`, and `&&=` restore the cache before the
  dereference. From 516.1668, the element is read with `ListGet` and dereferenced through
  `cache_key`, including nested elements (`*a?.l[1][2]`, `*a?.o.l[1][2]`, `*a?.g().l[1]`,
  `*a?.l[1][2] += 1`).
- **Call's field or `::` static in the last segment:** From 516.1668, the place is read, stored in
  `cache_key`, and dereferenced through `cache_key`, restoring the cache before the dereference (or
  after the write for `=`). Before 516.1668, a `::` static in that position first evaluates the
  expression before `::`.

DreamMaker refuses `(*a?.l[1])++` and `++`, `+=`, or `||=` through a dereferenced call's field or
list element before 516.1668, and refuses `*a?.o::sv = 1`, `*a?.g().v = 1`, `*a?.l[1] = 1`, and
`var/r = (*a?.l[1] = 2)` in 516.1668–516.1672.

Before 516.1673, DreamMaker omits the `null` tests of `a?.b ||= v` and `&&=`, while dmasm keeps
them. With `*`, DreamMaker on those builds also orders the cache restore differently (for example,
`SetVar cache_key` before `PopCache` for `*a?.g().v ||= 1` in 516.1668–516.1672) as part of the
same difference.

## `del` through a safe chain

`del` through a safe chain (`?.`, `?:`, or `?[]`) clears the place before `Del` by pushing `null`,
walking the chain again with `SetCachePopJmpIfNull` at each safe access, and writing `null` only if
every safe access found an object (`del a?.g()` and `del a?.type` write nothing). When the final
segment consists of plain fields, the write omits the `PushCache` and `PopCache` wrapper used by an
assignment or `++` through the same chain. A segment with a call, a `::` static, or a list element
still saves the cache around its write. `del` through a dereferenced safe chain (`del *a?.v`,
`del *a?.o?.v`, `del *a?.o.v`, `del *a?.l[1]`) clears the place the same way, writing `null` through
the dereference inside the skip. DreamMaker refuses `del *a?.l[1]` in 516.1668–516.1672. Still
different in bytecode: `del *a?.v++`, and `del` through a dereferenced safe chain ending in a call's
field, a `::` static, or a call (`del *a?.g().v`, `del *a?.o::sv`, `del *a?.g()`, differing in
cache-restore order).

## `initial()` and `issaved()`

DreamMaker compiles the argument of `initial()` and `issaved()` without the `null` tests of its safe
accesses. The chain splits into segments at each `?.`:

- Each segment before the last enters with `SetVar cache; PushCache` and evaluates as an ordinary
  chain. Before the final read, the cache is restored once per saved segment back to the object
  before the first `?.`.
- In the last segment, a `::` static followed by more of the chain ends a saved segment
  (`initial(a?.o::s.x)` emits `PushCache; GetVar global("s"); SetVar cache; PopCache; GetVar
  initial(cache["x"])`). A `::` static at the very end, or a `::` on a non-static variable, starts
  the last segment instead (`initial(a?.o::n)`, `initial(a?.o::x)`, `initial(a?.o::type)`).
- Evaluating a segment starts from its last `::` static and skips everything before it
  (`initial(a?.o::s.o::s.x)` evaluates only `global("s")`).
- A static reached with `.` (`initial(a?.s.x)`, `initial(a?.s?.x)`) is read as `global("s")`.
- A `::` on a non-static variable in the last segment followed by more of the chain is read with
  `initial()` and stored in the cache (`initial(a?.o::o.x)` emits `GetVar initial(cache["o"]);
  SetVar cache; GetVar initial(cache["x"])`).

Because the cache is restored before the final read, a multi-segment chain ending in a field or a
non-static `::` variable (such as `initial(a?.o?.x)`, `initial(a?.o::s.x)`, or `initial(a?.o::x)`)
reads that variable from the object before the first `?.`. dmasm reproduces this behavior and emits
the BYOND bug warning `ByondSafeInitialReceiver` whenever the argument of `initial()` or `issaved()`
has more than one segment and ends in a field or a non-static `::` variable. No warning is emitted
when the argument ends in a `::` static or a static reached with `.`, whose default is the static's
own.

Limit: dmasm does not yet support `initial(a?.l[1])`, `initial(a?.g().x)`, `initial(a?[1])`, or the
same forms with `issaved()`. It refuses them even though DreamMaker compiles them.

## Applies to

- `dmasm/compiler/src/compiler/assignment.rs`: `emit_value_assignment`
- `dmasm/compiler/src/compiler/builtin_procs.rs`: `initial_safe`, `safe_initial_place`, and the
  `initial()` and `issaved()` arms of `emit_code`
- `dmasm/compiler/src/compiler/follow.rs`: `emit_safe`, `emit_safe_inner`, `emit_from_cache`
- `dmasm/compiler/src/compiler/statements.rs`: `safe_chain` (the `deref` field of `SafeChain`),
  `emit_safe_chain_write`, `emit_safe_logical_assign`, the `untyped` field of the safe write
  segments, `emit_safe_clear`, `emit_expr_statement`
- `dmasm/compiler/src/target.rs`: `derefs_safe_chain_before_restoring_cache`,
  `restores_cache_for_safe_element`
