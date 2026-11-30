# Finding the slots of statics and consts

BYOND stores type and proc statics and consts among the globals under their own names: a type's
appear in its declared variables, while a proc's appear only as the IDs its bytecode reads for its
own locals. Because a proc static's slot is named after the local and nothing distinguishes it from
a global's slot, several slots can share one name. All overrides of a proc share one static scope,
so the scope alone does not say which override declared a static.

- Slots of proc statics and consts created or found by reloads are recorded in `PROC_LOCALS` and
  stay classified as a local's even after the local is renamed.
- A global's slot is the sole remaining slot of its name in
  [the global variable list](../auxtools/0016-the-global-value-table-holds-defaults-and-the-global-var-list-stays-sorted.md)
  after excluding type statics and consts, recorded proc locals, and the statics of every proc
  whose source declares a static or const local of that name. For each such proc, those excluded
  statics are the slots it reads as its own (distinguished from its reads of the global by pairing
  its source with its bytecode) and any slots the global init proc assigns within the proc's lines.
  If several slots remain, a slot that one of those procs reads as the global decides. Otherwise,
  the lookup fails rather than guessing. Without debug information, a static that only the global
  init proc sets cannot be excluded.
- The list the world keeps for evaluation always matches the source it currently runs. Each reload
  request carries both the list for the source running before the reload (`shadowing_procs`) and the
  root variable names and list for the source being applied (`source_globals`). The world stores
  `source_globals` when it applies the reload, so the list and the code change together and no
  evaluation sees a list for a different source. The launcher sends the names and list in the
  one-way `SourceGlobals` request when hot reload starts watching the source and when a world
  reconnects after a reboot or a rebuild, computing them once per source.
- The debugger's globals scope lists each global once, reading its value from the slot this lookup
  finds and writing to that slot when setting it. Type statics and consts appear as `TYPE::name`
  under their declaring type (the topmost type whose declared variables hold the slot, because a
  subtype's declared variables repeat its ancestors' statics). Names that are not root variables of
  the source are not globals and are omitted, along with proc statics that the lookup distinguishes
  from a global. Before the world receives the source's names, a proc static that is the sole
  variable of its name cannot be distinguished from a global and appears under its own name.
- `vars` resolves to the single slot named `vars` outside the global variable list that code reads
  as a global.
- A proc static in a global initializer uses the owner the compiler names for each initializer to
  find its slot in the right override. One with no owner belongs to a proc the world does not have
  yet, so it takes only a slot added by the same reload, never one found by name.
- A type static or const resolves first to a static staged by this reload or to the only slot with
  that name, and next on its declaring type before any name-based guess. After a parent change, the
  code may have referred to another variable of the same name, and checking the declaring type keeps
  it on the declared one.

## Statics set only by the global init proc

A static whose initializer runs at world start and that the proc's old code never reads appears only
in the global init proc, which marks the assignment with the line of the static's declaration. With
debug information, the reload takes that slot from the global init proc's code for that name within
the proc's lines, if exactly one slot matches.

Because a reload renumbers the lines of procs it moves or replaces without renumbering the global
init proc, `PLACES_AT_INIT` remembers each proc's lines as they were when the global init proc was
installed. A reload clears `PLACES_AT_INIT` when it replaces the global init proc.

A reload deferred to `world/New` because of resource files installs its global init proc early and
its procs later, from the same source. Only if the early reload actually replaces the global init
proc does it clear `PLACES_AT_INIT` and stop recording proc lines until the waiting reloads are
applied. In that window, a reloaded proc's lookup uses the lines of its new code instead of its
current lines. A second reload queued before `world/New` looks for its owners' statics in the first
reload's global init proc using the procs' build lines, so it may not find them. Its early global
init then fails with a warning that a reboot will use the build's initializers.

## Applies to

- `debug_server/src/hot_reload.rs`: `PROC_LOCALS`, `PLACES_AT_INIT`, `owned_slots`, `owned_slot`,
  `global_slots`, `prepare_redeclared`, `WorldGlobals::place_at_init`, `WorldGlobals::global_slot`,
  `SOURCE_GLOBALS`, `source_globals_given`, `apply`, `listed_globals`, `listed_global_slot`, `type_static_owners`,
  `WorldGlobals::initialized_within`,
  `reload_applied_ahead_of_its_procs`, `deferred_reloads_applied`, `ReloadEnv::get_global_index`
- `debug_server/src/server/reload.rs`: `hot_reload`, `world_data_loaded`
- `debug_server/src/server/values.rs`: `listed_globals`, `Server::globals_to_variables`,
  `Server::set_variable`
- `debug_server/src/server/render.rs`: the globals and built-ins case
- `auxtools-cli/src/reload.rs`: `shadowing_procs`, `source_globals`
- `auxtools-cli/src/code.rs`: `Code::give_globals`, `Code::reload`, `Event::SourceGlobals`
- `dmasm/reload/src/reload.rs`: `Snapshot::with_kept`
