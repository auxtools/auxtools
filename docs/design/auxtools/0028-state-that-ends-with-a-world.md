# State that ends with a world

Because a [`Byond`](0027-the-byond-token.md) token does not guarantee a live world, world shutdown
releases all per-world state auxtools holds: the `byond_string!` names, the bytecode records, the
local names, the hooks, the proc lookup, and the variable-name table (for `variable_names`, see
[two-stage initialization](0020-when-each-init-stage-runs-and-what-the-world-load-init-waits-for.md)).
Code that reads this state checks that it is present and returns `ErrorKind::NoWorld`,
`HookFailure::NoWorld`, `None`, or an empty `Vec` otherwise.

- **Names.** A `byond_string!` name holds no BYOND data of its own, only a per-world ID that world
  shutdown clears, so a name kept across shutdown cannot dangle and returns `ErrorKind::NoWorld`
  instead.
- **Procs.** The proc lookup is `None` between worlds. Hooking and `Byond::proc_by_id` both require
  it (`tables_live`), which prevents a `Proc` kept from an earlier world from hooking whatever proc
  takes its ID while no world is initialized. `Proc::call` and the other operations on `Proc` check
  only that the proc's entry exists.

A failed initialization (a failed `auxtools_init` or a failed world-load initialization) releases
the same per-world state as world shutdown (the `byond_string!` names, the bytecode records, the
local names, the hooks, and the proc lookup) rather than leaving names interned. It does not run
`#[shutdown(world)]` callbacks and leaves the initialization stage unchanged, so `auxtools_shutdown`
can still run them (see
[two-stage initialization](0020-when-each-init-stage-runs-and-what-the-world-load-init-waits-for.md)
for when that happens).

`Value`'s `Drop` releases a reference only for the tags BYOND counts (not `null` or numbers), so
values made without BYOND never call into it.

## Applies to

- `auxtools/src/var_name.rs`: `VarName`, `IntoVarName`, `forget_all`
- `auxtools/src/proc.rs`: `TABLES`, `tables_live`, `clear_procs`
- `auxtools/src/hooks.rs`: `Proc::hook`, `hook_path`, `HookFailure`
- `auxtools/src/byond.rs`: `Byond::proc_by_id`
- `auxtools/src/raw_types/strings.rs`: `variable_name`
- `auxtools/src/value.rs`: `counts_references`, `Value`
- `auxtools/src/lib.rs`: `shutdown_partial`, `forget_world`
