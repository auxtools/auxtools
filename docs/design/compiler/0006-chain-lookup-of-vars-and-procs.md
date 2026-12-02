# Chain lookup of variables and procs

In a chain such as `a.b.c`, `a:b()`, or `x::name`, DreamMaker resolves each step from the preceding
value's type, falling back to an untyped search across the type tree in several positions. dmasm
must find the same target because the variable decides whether a read is a static global, a const,
or a plain field (see
[reading static and const variables from global slots](0004-statics-and-consts-are-read-from-global-slots.md)),
and the proc decides the call's name and return type.

## Typing and lookup rules

- After an index, DreamMaker ignores the list's declared element type, so a field of a list element
  is looked up untyped.
- After a call to a proc defined in code, only `.` uses the proc's declared `as /type` return type.
  With no declared return type, `.` falls back to the untyped search. `:` after a call is always
  untyped.
- A built-in proc's result is untyped and is treated as a plain value rather than a call result.
  `.name` after a built-in proc therefore finds no declaration (a plain field), unlike `.name`
  after a user proc with no declared return type.
- Untyped `x:name` resolves to `x`'s own or inherited variable if its type has one, or else the
  last declaration among its subtypes, or else (and always when `x` has no type) the last
  declaration among all types. Because `/list` has no subtypes declaring variables, it searches
  every type.
- `x:name()` searches procs the same way (every type when untyped or `/list`) and never finds a
  global proc.
- `x::name` names a variable of `x`'s declared type, or what an untyped `x:name` finds when `x` has
  no type.
- `global.name` and `global:name` resolve only to variables declared at the root, either a global
  declared in code or a built-in global such as `vars`. DreamMaker rejects type or proc `static`
  and `var/global` variables, along with object variables such as `type`, as undefined variables.
- At the head of a `::` type path, `.` searches upward: `/datum/config.settings` resolves to
  `/datum/config/settings`, then `/datum/settings`, then `/settings`.

In these rules, "last" means last in DreamMaker's visiting order, where a type's subtypes follow
it. `VisitingOrder` is computed once per object tree and passed alongside the tree. It is never
cached by the tree's address, because a new tree allocated at a reused address would inherit an
older tree's order. Name lookup also uses no thread-local storage, because debugger expressions are
compiled on BYOND's main thread, where thread-local access is avoided.

## Applies to

- `dmasm/compiler/src/compiler/procs.rs`: `After`, `field_var`, `call_result`, `start_type`,
  `colon_var`, `colon_proc_type`, `callee_type`, `scope_var`, `last_declaring`, `scope_head_type`,
  `VisitingOrder`, `is_root_global`
- `dmasm/compiler/src/compiler/follow.rs`: the `Field` arm of the chain
- `dmasm/reload/src/reload.rs`: `Snapshot::from_tree`
