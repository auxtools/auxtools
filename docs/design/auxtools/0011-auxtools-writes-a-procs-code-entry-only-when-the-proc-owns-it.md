# Owning a proc's bytecode entry before modifying it

A proc's code lives in a code entry in BYOND's misc table, where procs with identical bytecode and
other misc users (such as a proc's locals table) can share one entry, so an entry may be modified in
place only when nothing else uses it. A running BYOND frame keeps a pointer to the code buffer it
started with and continues executing it after the proc gets new code, while breakpoints patch a
buffer in place while it runs.

Rather than scanning for every user of an entry, the bytecode manager treats a proc as owning its
entry only when this library created it for that proc and its reference count is still exactly `1`.
Interning takes a reference, so anything else that names a code entry must take a reference too, or
the manager can modify an entry it wrongly believes it alone uses. Before changing a proc's entry,
the manager gives the proc a new entry unless it already owns one. The old entry keeps its words so
no other user sees a change, and because each library creates its own entries, two libraries never
modify the same entry.

`new_entry` appends a serial word before interning so BYOND (which shares entries with identical
words) never returns an existing entry, accepting the result only if it has one reference and those
exact words and trying another serial otherwise. Because each auxtools library counts serials from
the same starting value, that retry keeps two libraries from sharing an entry. Afterward, the
entry's word count excludes the serial. As a deliberate cost, each new entry permanently consumes
one misc entry because `intern_misc` takes a reference that is never released.

- **`own_code` vs. `copy_code` and `set_bytecode`:** `own_code` keeps the code at its address by
  having the proc's new entry take over the existing buffer while the old entry gets a copy, so the
  proc's running frames execute later patches. Its caller vouches that no other library replaced the
  proc's code, since that library would free the buffer at shutdown. `copy_code` and `set_bytecode`
  give the proc a buffer at a new address instead.
- **Allocation keys:** Allocations are keyed by proc and the words the buffer was created with, not
  its current words, because breakpoints patch buffers in place.
- **Old code and shutdown:** `retired_by_address` and the original-code map stay alive until
  shutdown so `bytecode_at` can read the code old frames execute. The first code an auxtools-created
  entry pointed to stays valid while the world lives, so `bytecode_at` reads it without holding a
  reference. At shutdown, each entry whose code `set_bytecode` replaced is pointed back at its
  original code unless something else holds a reference to it, and buffers a frame still executes or
  that a still-referenced entry points to are leaked rather than freed.

## Applies to

- `auxtools/src/bytecode_manager.rs`: `State`, `new_entry`, `owned_entry`, `give_own_entry`,
  `own_code`, `copy_code`, `set_bytecode`, `remember_bytecode`, `bytecode_at`, `shutdown`
