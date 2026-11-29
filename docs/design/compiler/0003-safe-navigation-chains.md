# Cache use and typing in `?.` and `?:` chains

A safe access (`a?.b` or `a?:b`) tests its object for `null` and skips the rest of the expression
when it is `null`. DreamMaker compiles safe chains with the following cache and typing rules, which
dmasm matches:

- Each `?.` starts a new chain from the cache.
- `initial(a?.b)` reads `a.b` whether or not the `null` check applies. With several `?.` operators
  inside `initial()`, DreamMaker saves the cache around each `?.` after the first so the variable
  is read from the object the first `?.` found.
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
- `del` through a safe chain (`?.`, `?:`, or `?[]`) clears the place before `Del` by pushing
  `null`, walking the chain again with `SetCachePopJmpIfNull` at each safe access, and writing
  `null` only if every safe access found an object (`del a?.g()` and `del a?.type` write nothing).
  When the final segment consists of plain fields, the write omits the `PushCache` and `PopCache`
  wrapper used by an assignment or `++` through the same chain. A segment with a call, a `::`
  static, or a list element still saves the cache around its write.
- From BYOND build 516.1685, `a?.L[k] += v` restores the cache after the right-hand side. Earlier
  builds read the list from whatever the right-hand side left in the cache. dmasm follows the
  target build.

## Applies to

- `dmasm/compiler/src/compiler/builtin_procs.rs`: `initial_safe` and the `initial()` arm of
  `emit_code`
- `dmasm/compiler/src/compiler/follow.rs`: `emit_safe_inner`, `emit_from_cache`
- `dmasm/compiler/src/compiler/statements.rs`: the `untyped` field of the safe write segments,
  `emit_safe_clear`
- `dmasm/compiler/src/target.rs`: `restores_cache_for_safe_element`
