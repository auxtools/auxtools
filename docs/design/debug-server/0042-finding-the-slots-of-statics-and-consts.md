# Finding the slots of statics and consts

BYOND stores the statics and consts of types and procs among the globals under their own names. A
type's statics and consts appear in its declared variables, whereas a proc's appear only as the IDs
its bytecode reads for its own locals. Because BYOND names a proc static's slot after the local and
nothing in the world distinguishes it from a global's slot, several slots can share the same name.
In addition, all overrides of a proc share one scope for their static locals, so a static's scope
alone cannot indicate which override declared it.

Hot reloads disambiguate global, type, and proc slots with four rules:

- The debugger records the slots of proc statics and consts that reloads created or found in
  `PROC_LOCALS`. A slot remains classified as a local's even after the local is renamed.
- To find a true global by name, the reload first excludes IDs that are type statics, recorded proc
  locals, or IDs that procs read for their own locals.
- For a proc static in a global initializer, the reload uses the owner named by the compiler for
  each initializer to find the static's slot in the right override. A proc static with no owner
  belongs to a proc the running world does not yet have, so it uses only a slot added by the same
  reload, never one found by name.
- A type static or const resolves on its declaring type before name-based guesses, taking a static
  staged by the current reload or the only slot with that name first. This matters after a type
  changes parent, because its code may have referred to another variable of the same name, and the
  rule keeps it on the declared one.

## Statics set only by the global init proc

A static whose initializer runs at world start and that the proc's old code never reads appears
only in the global init proc, which marks the assignment with the line of the static's declaration.
When debug information is available, the reload takes that static's slot from the global init
proc's code for that name within the proc's lines, provided exactly one slot matches.

The lookup uses the proc's lines as they were when the global init proc was installed, tracked in
`PLACES_AT_INIT`, because a reload renumbers the lines of procs it moves or replaces without
renumbering the global init proc. A reload records a proc's lines before changing that proc's code
for the first time, and clears them all when it replaces the global init proc or when the world
ends.

When a reload is deferred until `world/New` because of resource files, it installs its global init
proc early (before world resources load) and installs its procs later at `world/New`. Because that
global init proc was built from the same source as those procs, the reload clears `PLACES_AT_INIT`
and stops recording proc lines until the reloads waiting for `world/New` have been applied. This
happens only when the early reload actually replaces the global init proc: if it leaves the build's
global init proc in place (for example, when the new one cannot be prepared), nothing changes.
During that window, the procs in the running world still have their build lines, whereas the waiting
reload's procs are about to receive the lines that global init proc was built from, so a reloaded
proc's lookup uses the lines of its new code instead of its current lines. A second reload queued
before `world/New` looks for its owners' statics in the first reload's global init proc using the
procs' build lines, so it may not find them, in which case its early global init fails with the
warning that a reboot will use the build's global and static initializers.

## Applies to

- `debug_server/src/hot_reload.rs`: `PROC_LOCALS`, `PLACES_AT_INIT`, `owned_slots`, `owned_slot`,
  `global_slots`, `prepare_redeclared`, `WorldGlobals::place_at_init`,
  `reload_applied_ahead_of_its_procs`, `deferred_reloads_applied`, `ReloadEnv::get_global_index`
- `debug_server/src/server/reload.rs`: `hot_reload`, `world_data_loaded`
