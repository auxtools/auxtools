# auxtools

The `auxtools` crate lets native Rust libraries for BYOND hook DM procs, read and mutate BYOND
values, lists, and strings, call DM procs, and subscribe to runtime errors. See the
[API documentation](https://docs.rs/auxtools) for the Rust API and the
[user guide](https://github.com/auxtools/auxtools/blob/master/docs/rust-library.md) for lifecycle,
error handling, and thread-safety rules.

## Setup

BYOND is 32-bit, so build your crate as a `cdylib` targeting `i686-unknown-linux-gnu` or
`i686-pc-windows-msvc` (minimum supported Rust version: `1.88`):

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

## Example

A `#[hook]` replaces a DM proc's body with a Rust function once DM calls `auxtools_init`:

```rust
use auxtools::*;

#[hook("/proc/add_one")]
fn add_one(x: Value) {
	Ok(Value::from(x.as_number()? + 1.0))
}
```

On the DM side, declare the hooked proc and `/proc/auxtools_stack_trace(msg)`, call `auxtools_init`
on startup, and call `auxtools_shutdown` before rebooting or exiting:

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

More complete examples are in
[`auxtools/examples`](https://github.com/auxtools/auxtools/tree/master/auxtools/examples). Build
any of them with `cargo build --release --example NAME --target i686-unknown-linux-gnu`, and check
the top comment of each file for the DM side:

- [`text_distance.rs`](https://github.com/auxtools/auxtools/blob/master/auxtools/examples/text_distance.rs):
  a native function exposed with `byond_ffi_fn!` and with `#[hook]`
- [`list_queries.rs`](https://github.com/auxtools/auxtools/blob/master/auxtools/examples/list_queries.rs):
  reading and building lists
- [`weak_watchers.rs`](https://github.com/auxtools/auxtools/blob/master/auxtools/examples/weak_watchers.rs):
  keeping `WeakValue`s across calls
- [`world_state.rs`](https://github.com/auxtools/auxtools/blob/master/auxtools/examples/world_state.rs):
  state for one world with `#[init]` and `#[shutdown]`
- [`error_handling.rs`](https://github.com/auxtools/auxtools/blob/master/auxtools/examples/error_handling.rs):
  runtime errors, `catch_panic`, and `#[runtime_handler]`

## License

Licensed under `MIT AND MPL-2.0`: the crate is under the
[MIT License](https://github.com/auxtools/auxtools/blob/master/LICENSE), and the `src/byond_scan`
scanner module from `byond-scan` is under
[MPL-2.0](https://github.com/auxtools/auxtools/blob/master/auxtools/src/byond_scan/LICENSE.md).
