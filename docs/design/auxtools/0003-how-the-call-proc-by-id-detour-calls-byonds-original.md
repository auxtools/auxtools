# Calling BYOND's original `call_proc_by_id` from the detour

The `call_proc_by_id` detour runs on every DM proc call, so `call_proc_by_id_entry` is a naked
assembly fast path.

## Linux stack layout and register preservation

Linux `call_proc_by_id` is `cdecl` without `regparm`: twelve argument dwords on the stack, starting
with a hidden 4-byte return buffer that the function pops itself (`retn 4`), leaving its address in
`EAX`. Windows has no hidden buffer, so the proc ID sits at `[esp+0x14]` on Linux and `[esp+0x10]`
on Windows.

Linux BYOND's `call_proc_by_id` omits `PushCacheKey` from its stack count, so expressions such as
`L[k] ||= f(args.Copy())` overrun the stack and clobber the caller's saved `EBX`, `ESI`, `EDI`, and
`EBP`. Windows BYOND preserves its callee-saved registers. On Linux, both callers of the original
(the Rust fast path and `call_keeping_registers` in `hooks.cpp`) must therefore save and restore
those four registers, because dropping either brings the clobbering back. Both keep the stack
16-byte aligned at the call and add back 56 bytes (not 60) afterward because the original pops its
hidden return buffer.

## Hook table storage and thread checks

The hook table is a plain static in `GameThreadOnly` rather than a `thread_local!`. In a Linux
`.so`, every `thread_local!` access calls `__tls_get_addr`, which is too slow for a table checked on
every proc call. Only BYOND's thread may touch it. How the table is laid out and counted in
`HOOKED_LOW_WORDS` is in [raw proc hooks](0026-raw-proc-hooks.md).

Public entry points that read or modify the hook table call `byond_thread::assert_on_it` and panic
off BYOND's thread. The per-call path stays unchecked because BYOND only calls it on its own thread
and a check would cost every proc call. `assert_on_it` reads the thread ID with
`GetCurrentThreadId` on Windows and `pthread_self` on Linux, which read the thread block through a
segment register rather than using `std::thread::current` (thread-local storage) or `gettid` (a
system call). `init_with` records the thread at its start, since it always runs on BYOND's thread
(from `auxtools_init`, or from the proc call that completes a world-load initialization). Because
`init_on_world_load` may run on another thread, it records nothing and does not clear hooks, and no
hooks can exist before its deferred initialization runs.

## Applies to

- `auxtools/src/hooks.rs`: `call_proc_by_id_entry`, `PROC_ID_ARGUMENT`, `HOOKED_LOW_WORDS`,
  `GameThreadOnly`, `PROC_HOOKS`, `hook`, `unhook`, `Proc::hook`, `Proc::hook_raw`, `Proc::unhook`,
  `Proc::is_hooked`, `clear_hooks`
- `auxtools/src/byond_thread.rs`: `record`, `assert_on_it`
- `auxtools/src/lib.rs`: `init_with`, `init_on_world_load`
- `auxtools/src/hooks.cpp`: `call_keeping_registers`, `call_original`, `CallProcById_Ptr`
