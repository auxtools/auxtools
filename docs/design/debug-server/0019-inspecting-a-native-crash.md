# Inspecting a native crash

A native crash is an uncaught runtime stop (`native exception`). Continuing lets the process
exit. On Windows the unhandled exception filter returns `EXCEPTION_EXECUTE_HANDLER`.

On Linux the signal handler restores the previous disposition before inspecting anything.
Only the first fault on BYOND's thread can use the debugger. Other threads retry the
faulting instruction under the previous disposition. Software signals are forwarded without
a stop except for `SIGABRT`, which `abort()` sends to its own thread.

Debugger operations allocate and take locks, so the signal handler redirects signal return
to a separate stack. The i686 C ABI requires a clear direction flag and a 16-byte aligned
argument area immediately above the return address. The reporter never returns to the
damaged stack. It re-raises the signal, so a core dump can point at the re-raise. Use the
original instruction address in the log. Inspection is best effort if the fault interrupted
the allocator or a lock holder.

The report runs inside `auxtools::catch_panic`, because a panic escaping the filter would abort the
process instead. After a native exception, the DM frame may be corrupt and reading it can fault
again, so the report prints the native exception first and reads the DM context last.

Because the reporter runs on the faulting thread, that thread may already hold the code index lock or
the journal's frame cache lock. Both are taken with `try_lock`: `index` returns `None` so callers
read code uncached, and `journal_stack` skips its cache.

## Applies to

- `debug_server/src/crash_handler_linux.rs`: `install_handlers`, `fault`, `ReportStack`, `report`, `uninstall`
- `debug_server/src/crash_handler_windows.rs`: `exception_filter`, `report`
- `debug_server/src/code_index.rs`: `index`
- `debug_server/src/server/journaling.rs`: `journal_stack`
