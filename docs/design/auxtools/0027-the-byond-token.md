# The `Byond` token and `ByondCell`

A `Byond` is proof of two things: the code runs on BYOND's thread, and auxtools has found BYOND's
functions (its first initialization succeeded and `auxtools_full_shutdown` has not run since). It is
zero-sized, `Copy`, and neither `Send` nor `Sync`, so it cannot leave the thread it was made on.
With one in hand, calling BYOND's functions cannot race BYOND or go through a null function
pointer, so the API checks nothing else for memory safety.

## Initialization, not a live world

A `Byond` does not mean a world is live. Libraries keep tokens and values across a world's end, and
shutdown can run while a hook is still on the stack (a hook can call DM that calls
`auxtools_shutdown`), so a token's guarantee cannot depend on the world. What a world's end frees is
per-world state, and the code that reads it checks for it instead. BYOND's function pointers stay
valid after `auxtools_full_shutdown` as long as the library is loaded, so a token kept across it
still calls valid functions.

There is no lifetime parameter on `Byond` or `Value` (owner's decision): a `Value` kept past its
world may name nothing or another object, which is not a memory-safety problem.

## The thread check

`Byond::try_new` compares the current thread with the one `byond_thread::record` stored, using
`GetCurrentThreadId` on Windows and `pthread_self` on Linux: both read the thread block through a
segment register, unlike `std::thread::current` (thread-local storage) or `gettid` (a system call).
`record` stores the thread once and refuses a different one later, so the thread a token stands for
never changes while tokens exist. Nothing is recorded before the first initialization, so
`try_new` fails until then.

## `ByondCell`

`ByondCell::new` takes an initializer `fn() -> T` and creates the value on the first `get`, which
requires a `Byond`. Because the value is only ever created and used on BYOND's thread,
`ByondCell<T>` is soundly `Sync` for every `T`. A non-`static` cell can still be constructed on
another thread's stack, lent to BYOND's thread by reference (`&ByondCell<T>` is `Send` because the
cell is `Sync`), initialized there, and dropped on the thread that created it without ever moving.
To keep `!Send` values (such as an `Rc` or a `Value`) from dropping off BYOND's thread, the cell
holds the value in a `ManuallyDrop` and its `Drop` drops it only on BYOND's thread, leaking it on
any other thread.

`get` returns `DMResult<&T>` and sets a flag while the initializer runs so that a reentrant `get` on
the same cell (directly from the initializer or through DM code calling back into the library)
returns `ErrorKind::ReentrantInit` instead of invoking the initializer again. Using standard
`OnceCell` would re-run the initializer on re-entry, either recursing until the stack overflows
(terminating the process where `catch_panic` cannot catch it) or panicking inside auxtools, which
would violate the guarantee that safe code cannot make auxtools panic. Keeping an infallible `get`
with a documented panic was rejected for the same reason.

Two simpler alternatives were rejected for `ByondCell`. Taking `T` directly
(`const fn new(value: T)`) would build the value wherever the cell is constructed, allowing a
`!Send` value such as an `Rc` to be created on another thread that keeps clones and then accessed
from BYOND's thread, causing a data race in safe code. Restricting `Sync` to `T: Send` would rule
out `!Send` state such as the `Rc` snapshot that `instruction_hooking` keeps in a `ByondCell`.

Storing BYOND-thread state in a `ByondCell` `static` avoids `thread_local!`, which calls
`__tls_get_addr` on every access in a Linux `.so`.

## Unloading the library

On Windows, auxtools pins its DLL in memory unless the library asks otherwise. Unpinning is
`unsafe`: once unpinned, `auxtools_full_shutdown` calls `FreeLibrary`, and the library must
guarantee that none of its code runs after BYOND releases the DLL (no running threads and no frame
of the library on any stack), which the compiler cannot check. `pin_dll!(unsafe false)` is therefore
the only way to unpin. The macro puts the caller's own `unsafe` token on the `unsafe` block it
generates, so a crate with `#![forbid(unsafe_code)]` cannot unpin. It registers a marker through
`inventory` instead of setting a flag, and whether full shutdown frees the DLL is recorded at
initialization when the DLL is pinned or left unpinned. A public flag set from a constructor was
rejected because it lets safe code unpin.

The `ctor` crate is exposed only under `internals` (for the debug server), not re-exported to
libraries. Its `#[ctor]` and `#[dtor]` attributes let safe code define loader callbacks through
which a panic would unwind into the dynamic loader.

## Applies to

- `auxtools/src/byond.rs`: `Byond`, `Byond::try_new`, `Byond::new_unchecked`, `ByondUnavailable`,
  `ByondCell`
- `auxtools/src/byond_thread.rs`: `record`, `recorded`, `on_it`
- `auxtools-impl/src/lib.rs`: `pin_dll`
- `auxtools/src/lib.rs`: `pin_dll`, `FREE_AT_FULL_SHUTDOWN`, `__macro_support`
- `auxtools/src/internals.rs`: `ctor`
