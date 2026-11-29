# How the launcher starts a world

Starting a BYOND world under auxtools requires ordering arguments as DreamDaemon and DreamSeeker
expect, preventing duplicate debug library loads, injecting the library before BYOND runs, and
tying the world process lifetime to the launcher.

## Arguments and environment

- **Port argument order:** DreamDaemon and DreamSeeker expect the port as the first argument after
  the `.dmb`, ahead of all other arguments. Whenever a port is supplied, the launcher places it
  first and appends the remaining arguments after it.
- **Clearing `AUXTOOLS_DEBUG_DLL`:** Some worlds load the debug library themselves using the path
  in `AUXTOOLS_DEBUG_DLL`. Because the launcher already loads the debug library, it removes
  `AUXTOOLS_DEBUG_DLL` from the world's environment so the world's own code cannot load it a second
  time.
- **Linux library loading:** On Linux, the launcher injects the debug library through `LD_PRELOAD`
  and prepends BYOND's directory to `LD_LIBRARY_PATH`.

## Windows entry-point injection and job ownership

Windows has no `LD_PRELOAD`, yet the debug library must still be loaded before BYOND's code begins
executing. Because both the launcher's injection code and the world process are 32-bit, `kernel32`
functions reside at the same addresses in both processes.

1. The launcher creates the world process in a suspended state.
2. It patches the process's entry point with a 6-byte sequence (`push stub; ret`) to jump to an
   injection stub it writes into the process's memory.
3. The stub saves registers, calls `LoadLibraryW` with the debug library path, looks up the
   `auxtools_debug_attach` export with `GetProcAddress`, and calls it. Both `LoadLibraryW` and
   `GetProcAddress` are called at the addresses read inside the launcher, which is valid because
   both processes are 32-bit.
4. The stub restores the original entry point bytes (which requires the entry point to be writable
   inside the process) and resumes execution at the entry point. If `LoadLibraryW` or
   `GetProcAddress` fails, the stub skips calling the export and only restores the entry point.

A small x86 emitter in `auxtools-cli/src/entry_stub.rs` builds both the patch and the stub with one
method per instruction: it computes `PATCH_LEN` from `push imm32` and `ret`, verifies that the built
patch has that length, and pads the stub code with `int3` to 64 bytes (`CODE_LEN`) before the saved
entry bytes, library path, and export name (panicking if the code does not fit). Each `jz` emits a
placeholder displacement and returns a handle that `land` fills in at the jump target, so the skip
branches stay correct when instructions between them change and any jump beyond the 127-byte
short-jump reach panics. To avoid literal offsets, the launcher reads the image base from the PEB
and then the entry point from the image's `IMAGE_DOS_HEADER` and `IMAGE_NT_HEADERS32` structs in
`winapi`.

To tie the world's lifetime to the launcher on Windows, the launcher assigns the world process to a
job object configured with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` before resuming it. When a world is
in a job object, `Game::kill` terminates the job with `TerminateJobObject`, which also terminates
any child processes started by the world. If `Job::new` fails to create the job object, set the
limit, or assign the process, the launcher still starts the world, warns that the world's child
processes will not be terminated with it and that the world will keep running if the launcher exits,
and falls back to `TerminateProcess` by process ID in `Game::kill`. Because the job handle is used
only to terminate and close the job, and Windows allows those operations from any thread, the
`windows::Job` wrapper is marked `Send`.

## Applies to

- `auxtools-cli/src/adapter/lifecycle.rs`: `Prepared::of`
- `auxtools-cli/src/game.rs`: `Game::start`, `Game::kill`, `windows::Job`
- `auxtools-cli/src/entry_stub.rs`: `PATCH_LEN`, `entry_patch`, `Stub`
- `auxtools-cli/src/inject.rs`: `attach_on_entry`, `ATTACH_EXPORT`
