# Two-stage initialization, world-load deferral, and failed initialization

auxtools initializes in two stages: the full initialization (locating BYOND's functions and
installing detours) lives for the process, while the partial initialization runs per world and ends
with a partial shutdown.

- **Per-world `variable_names`.** BYOND allocates a fresh `variable_names` table for each world, so
  `resolve_partial` reads the table and its count on every partial initialization and shutdown
  clears both. Caching it from the full initialization would point at the previous world's table.
- **Init function order.** `#[init(library)]` callbacks always run after the partial stage and
  before `#[init(world)]` callbacks, so the proc table and compile-time hooks are ready. With
  `init_on_world_load`, the full stage runs early and its callbacks wait for the partial stage at
  the first proc call.
- **Waiting for world load.** While a world loads, BYOND runs initialization procs on
  `InitVarRecorder` values while holding live pointers into the type table. Because deferred
  initialization could reallocate the type table under those pointers, `on_proc_call` skips calls
  whose `src` is an `InitVarRecorder`. The next call still comes before global init and `world/New`.
  After `shut_down_until_next_world_load` with an added proc, deferred initialization also waits
  until that proc's entry is gone or has changed so it does not run in the world that is still
  ending.
- **Finality of failed initialization.** A failed `auxtools_init` is final for the process: it
  releases all per-world state (see
  [state that ends with a world](0028-state-that-ends-with-a-world.md)), stores its `FAILED (...)`
  text in `INIT_FAILURE`, and every later `auxtools_init` returns that text without retrying because
  a retry would build on whatever the failed attempt left behind. If the failure came from an
  `#[init]` function, `auxtools_shutdown` afterwards still returns `SUCCESS`, whereas after an
  earlier failure the initialization stage never reaches initialized and `auxtools_shutdown` returns
  `FAILED (already shut down)`.
  Because nothing can initialize auxtools again in that process, `auxtest`'s failed-initialization
  check (`auxtest_failed_init`, in the last run of `do_tests`) must remain the last thing that needs
  auxtools.
- **Versioned struct layouts.** Some BYOND structs that auxtools reads (`ProcInstance`'s inner part
  and `ExecutionContext`, the frame) change layout by BYOND version and build: `ExecutionContext`
  uses the older layout on all Linux builds and on Windows builds before 516.1668, while
  `ProcInstance` uses the older layout before BYOND 516. `#[versioned]` structs pick their layout
  once (with a `Once`), at whichever comes first: the start of an initialization (`init_with`, right
  after the library stage has read the BYOND version and before anything else in that initialization
  runs) or the first time BYOND enters one of auxtools' detours (`Byond::entered_by_byond`). Under
  `init_on_world_load`, detours hand out tokens before the world-load initialization runs, covering
  `run_on_byond_thread` work at proc calls, `#[runtime_handler]` callbacks, and the debug server's
  runtime handler, which reads frames during the procs BYOND runs while loading the world. By the
  time BYOND enters a detour, the dynamic loader has run every constructor, so every `inventory`
  registration is present. Layouts cannot be picked in `version::init` itself: a library preloaded
  into DreamDaemon before the world loads (such as the debug server) calls `init_on_world_load`, and
  therefore `version::init`, from its own constructor, before every `inventory` registration has
  run. Picking layouts there would miss registrations that have not run yet. They cannot run as
  world-stage init functions either because frames can be read before the world stage finishes: a
  failed first `auxtools_init` releases the world's state (which walks the active frames), and
  `#[init(library)]` callbacks can call hooked procs whose hooks read the frame. Picking the layout
  later would leave those reads using the newest layout and reading wrong offsets on BYOND 515, on
  Linux, and on Windows builds before 516.1668.
- **Lifecycle transitions.** Only one lifecycle transition runs at a time. `auxtools_init`,
  `auxtools_shutdown`, `auxtools_full_shutdown`, the world-load initialization,
  `init_on_world_load`, and the `Byond` shutdown methods acquire a transition flag (released by a
  drop guard when they return). While the flag is held, the DM entry points return `FAILED (...)`,
  `init_on_world_load` returns an error, and the `Byond` shutdown methods do nothing. These
  transitions run library callbacks (`WorldLoad::prepare`, `#[init]`, and `#[shutdown]`) with a
  token before the initialization stage reflects the transition. Without the guard, a callback
  starting another transition would re-enter: a `#[shutdown(world)]` callback that shuts the world
  down again would recurse until the stack overflows, and a full shutdown run from inside a world
  shutdown would have its stage overwritten afterward, leaving the detours off while auxtools looks
  initialized.

## Applies to

- `auxtools/src/symbols.rs`: `resolve_partial`
- `auxtools/src/version.rs`: `select_layouts`, `VersionedInit`
- `auxtools-impl/src/versioned_struct.rs`: `generate_init_fn`
- `auxtools/src/bytecode_manager.rs`: `shutdown`
- `auxtools/src/lib.rs`: `init_with`, `init_on_world_load`, `shut_down_until_next_world_load`,
  `LIBRARY_INIT_FUNCS_PENDING`, `WORLD_LOAD_PENDING`, `ENDING_WORLD`, `on_proc_call`,
  `shutdown_partial`, `INIT_FAILURE`, `auxtools_init`, `Transition`, `IN_TRANSITION`,
  `auxtools_shutdown`, `auxtools_full_shutdown`, `shut_down_with_world`
- `auxtools/src/byond.rs`: `Byond::entered_by_byond`
- `tests/auxtest_host/auxtest_host.dm`: `do_tests`, `auxtest_failed_init`
- `tests/auxtest/src/lib.rs`: `auxtest_fail_next_init`
