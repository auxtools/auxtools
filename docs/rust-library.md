# The `auxtools` Rust library

The `auxtools` crate lets native Rust libraries hook DM procs, read and mutate BYOND values, lists,
and strings, call DM procs, and subscribe to runtime errors. For supported BYOND builds, see
[Supported BYOND builds](../README.md#supported-byond-builds), and for an overview of auxtools, see
[README.md](../README.md).

## Setup

Add `auxtools` from crates.io and build your crate as a 32-bit `cdylib` targeting
`i686-unknown-linux-gnu` or `i686-pc-windows-msvc` (minimum supported Rust version: `1.88`):

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
auxtools = "4"

[profile.dev.package.auxtools]
opt-level = 3
```

Without `[profile.dev.package.auxtools]`, dev builds compile `auxtools` unoptimized and the first
`auxtools_init` call takes minutes instead of seconds, making the world appear to hang on startup.

## Writing a hook

A `#[hook]` replaces a DM proc's body with a Rust function once DM calls `auxtools_init`:

```rust
use auxtools::*;

#[hook("/proc/add_one")]
fn add_one(x: Value) {
	Ok(Value::from(x.as_number()? + 1.0))
}
```

The world must declare the hooked proc, provide `/proc/auxtools_stack_trace(msg)` for error
reporting, call `auxtools_init` before invoking hooks, and call `auxtools_shutdown` before rebooting
or exiting:

```dm
/proc/add_one(x)
	CRASH("mylib is not loaded")

/proc/auxtools_stack_trace(msg)
	CRASH(msg)

/proc/mylib()
	return world.system_type == MS_WINDOWS ? "mylib.dll" : "./libmylib.so"

/world/New()
	var/result = call_ext(mylib(), "auxtools_init")()
	if(result != "SUCCESS")
		world.log << "mylib: [result]"
	. = ..()

/world/Reboot()
	call_ext(mylib(), "auxtools_shutdown")()
	. = ..()

/world/Del()
	call_ext(mylib(), "auxtools_shutdown")()
	. = ..()
```

## Raw proc hooks

A raw hook replaces a DM proc with an `unsafe extern "C"` function that takes BYOND's raw values
directly. Install it with `Proc::hook_raw`, for example from an `#[init(partial)]` function:

```rust
use auxtools::{
	init,
	raw_types::{
		funcs::dec_ref_count,
		procs::ProcId,
		values::{Value as RawValue, ValueData, ValueTag}
	},
	Proc
};

const PROC_TYPE_ARGLIST: u32 = 0x08;

unsafe extern "C" fn add_one(
	out: *mut RawValue,
	_src: RawValue,
	_usr: RawValue,
	args: *const RawValue,
	arg_count: u32,
	proc_type: u32,
	_override_depth: u32,
	_proc_id: ProcId
) -> u8 {
	if proc_type & PROC_TYPE_ARGLIST != 0 || arg_count < 1 || (*args).tag != ValueTag::Number {
		return 0;
	}
	let number = (*args).data.number;
	for i in 0..arg_count as usize {
		dec_ref_count(*args.add(i));
	}
	*out = RawValue {
		tag: ValueTag::Number,
		data: ValueData { number: number + 1.0 }
	};
	1
}

#[init(partial)]
fn install_raw_hooks() -> Result<(), String> {
	let proc = Proc::find("/proc/add_one").ok_or("missing /proc/add_one")?;
	unsafe { proc.hook_raw(add_one) }.map_err(|e| e.to_string())
}
```

A raw hook returns `1` when it handled the call, and any other value to have BYOND run the proc's
DM code instead. Before returning `1`, it writes a value into `out` that owns one reference
(numbers need none; take one for a string or other counted value with
`raw_types::funcs::inc_ref_count`) and releases each of the `arg_count` arguments once. Otherwise
it leaves `out` alone and releases nothing, because BYOND then runs the proc with the same
arguments. A call with bit `0x08` set in `proc_type` comes from `arglist()` and carries the list it
was given instead of the expanded arguments, so a hook that does not expand the list returns `0`.

Remove a raw hook with `Proc::unhook` or `hooks::unhook`. Shutdown and a failed initialization
remove every hook, and unlike `#[hook]`, raw hooks are not installed again, so install them for
each world. `Proc::hook_raw` returns `HookFailure::AlreadyHooked` if this library already has a
hook on that proc, and `HookFailure::CallsBypassDetour` on Linux BYOND builds before `516.1664`.
Returning that error from an `#[init]` function, as the example does, makes `auxtools_init` fail,
so a library that also runs on those builds should handle it there instead. Panics in a raw hook
are not caught.

## Lifecycle, error handling, and thread safety

`auxtools_init` returns `"SUCCESS"` on success or `"FAILED (...)"` with a reason. Returning
`Err(Runtime)` or panicking inside a hook (other than a raw hook) is caught before unwinding into
BYOND and forwarded to `/proc/auxtools_stack_trace` as a DM runtime error.

Touch BYOND values only on BYOND's main thread while a world is live (between `auxtools_init` and
`auxtools_shutdown`), and do not store a `Value` past the hook call that produced it. Keep a
`WeakValue` instead.

## Examples

Complete example libraries live in [`auxtools/examples`](../auxtools/examples). Build any of them
with `cargo build --release --example NAME --target i686-unknown-linux-gnu`, and check the top
comment of each file for the DM side:

- [`text_distance.rs`](../auxtools/examples/text_distance.rs): a native function exposed with
  `byond_ffi_fn!` and with `#[hook]`
- [`list_queries.rs`](../auxtools/examples/list_queries.rs): reading and building lists
- [`weak_watchers.rs`](../auxtools/examples/weak_watchers.rs): keeping `WeakValue`s across calls
- [`world_state.rs`](../auxtools/examples/world_state.rs): state for one world with `#[init]` and
  `#[shutdown]`
- [`error_handling.rs`](../auxtools/examples/error_handling.rs): runtime errors, `catch_panic`, and
  `#[runtime_handler]`

[tests/auxtest](../tests/auxtest) and its host world in [tests/auxtest_host](../tests/auxtest_host)
exercise most of the public API.
