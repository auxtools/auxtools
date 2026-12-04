# Running proc hooks and per-call work without holding locks

Proc hooks and `run_on_byond_thread` work can call DM procs (re-entering the proc-call path), register
hooks, and queue more work.

- `call_proc_by_id_hook` and `proc_starting` clone the hook's entry and drop the `PROC_HOOKS`
  `RefCell` borrow before running it, because holding it would panic if the hook installs or
  removes a hook, including removing itself.
- `on_proc_call` drains `PROC_CALL_WORK` and releases the mutex before running the work, because
  holding it would deadlock if work calls a DM proc.
- `on_proc_call` increments `PROC_CALLS` with a relaxed load and a relaxed store instead of an
  atomic read-modify-write, because only BYOND's thread writes it while other threads only read it.

## Applies to

- `auxtools/src/hooks.rs`: `call_proc_by_id_hook`, `proc_starting`
- `auxtools/src/lib.rs`: `on_proc_call`, `run_on_byond_thread`, `PROC_CALL_WORK`,
  `PROC_CALL_WORK_PENDING`, `PROC_CALLS`, `proc_calls`
