# Two-stage initialization, world-load deferral, and failed initialization

auxtools initializes in two stages: the full initialization (locating BYOND's functions and
installing detours) lives for the process, while the partial initialization runs per world and ends
with a partial shutdown.

- **Per-world `variable_names`.** BYOND allocates a fresh `variable_names` table for each world, so
  `resolve_partial` reads the table and its count on every partial initialization and shutdown
  clears both. Caching it from the full initialization would point at the previous world's table.
- **Init function order.** Full-init functions always run after the partial stage and before
  partial-init functions, so the proc table and compile-time hooks are ready. With
  `init_on_world_load`, the full stage runs early and its registered functions wait for the partial
  stage at the first proc call.
- **Waiting for world load.** While a world loads, BYOND runs initialization procs on
  `InitVarRecorder` values while holding live pointers into the type table. Because deferred
  initialization could reallocate the type table under those pointers, `on_proc_call` skips calls
  whose `src` is an `InitVarRecorder`. The next call still comes before global init and `world/New`.
  After `shut_down_until_next_world_load` with an added proc, deferred initialization also waits
  until that proc's entry is gone or has changed so it does not run in the world that is still
  ending.
- **Finality of failed initialization.** A failed `auxtools_init` is final for the process: it
  clears hooks and the proc lookup, stores its `FAILED (...)` text in `INIT_FAILURE`, and every
  later `auxtools_init` returns that text without retrying because a retry would build on whatever
  the failed attempt left behind. If the failure came from an `#[init]` function,
  `auxtools_shutdown` afterwards still returns `SUCCESS`, whereas after an earlier failure the
  initialization stage never reaches initialized and `auxtools_shutdown` returns
  `FAILED (already shut down)`.
  Because nothing can initialize auxtools again in that process, `auxtest`'s failed-initialization
  check (`auxtest_failed_init`, in the last run of `do_tests`) must remain the last thing that needs
  auxtools.

## Applies to

- `auxtools/src/symbols.rs`: `resolve_partial`
- `auxtools/src/lib.rs`: `init_with`, `init_on_world_load`, `shut_down_until_next_world_load`,
  `FULL_INIT_FUNCS_PENDING`, `WORLD_LOAD_PENDING`, `ENDING_WORLD`, `on_proc_call`,
  `shutdown_partial`, `INIT_FAILURE`, `auxtools_init`
- `tests/auxtest_host/auxtest_host.dm`: `do_tests`, `auxtest_failed_init`
- `tests/auxtest/src/lib.rs`: `auxtest_fail_next_init`
