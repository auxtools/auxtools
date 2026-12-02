//! Per-world state and lifecycle hooks. `/proc/remember_settings(settings)`
//! stores a settings datum and `/proc/setting(name)` reads a variable from it,
//! `/proc/tag_id(tag)` assigns each distinct string a small number (`1`, `2`,
//! ...), and `/proc/worlds_seen()` counts how many worlds this library has been
//! initialized in.
//!
//! BYOND is 32-bit, so build with a 32-bit target:
//!
//! ```sh
//! cargo build --release --example world_state --target i686-unknown-linux-gnu
//! # or on Windows:
//! cargo build --release --example world_state --target i686-pc-windows-msvc
//! ```
//!
//! This produces `libworld_state.so` on Linux and `world_state.dll` on Windows
//! under `target/<target>/release/examples/`. In a library of your own, set
//! `[lib] crate-type = ["cdylib"]`.
//!
//! On the DM side, use `"world_state.dll"` on Windows instead of
//! `"./libworld_state.so"`, and call `call_ext(lib, "auxtools_shutdown")()` in
//! `/world/Del()` and before `/world/Reboot()`.
//!
//! ```dm
//! /proc/remember_settings(settings)
//! 	CRASH("world_state is not loaded")
//!
//! /proc/setting(name)
//! 	CRASH("world_state is not loaded")
//!
//! /proc/tag_id(tag)
//! 	CRASH("world_state is not loaded")
//!
//! /proc/worlds_seen()
//! 	CRASH("world_state is not loaded")
//!
//! /datum/settings
//! 	var/difficulty = "hard"
//!
//! /world/New()
//! 	. = ..()
//! 	if(call_ext("./libworld_state.so", "auxtools_init")() == "SUCCESS")
//! 		remember_settings(new /datum/settings)
//! 		world.log << setting("difficulty") // "hard"
//! 		world.log << tag_id("red") // 1
//! ```

use std::{
	cell::{Cell, RefCell},
	collections::HashMap
};

use auxtools::*;

// `Value` is neither `Send` nor `Sync`, so kept values live in a
// `thread_local!` instead of a `static`. Hooks, init callbacks, and shutdown
// callbacks all run on BYOND's thread.
thread_local! {
	static SETTINGS: RefCell<Option<Value>> = const { RefCell::new(None) };
	static TAG_IDS: RefCell<HashMap<String, u32>> = RefCell::new(HashMap::new());
	static WORLDS_SEEN: Cell<u32> = const { Cell::new(0) };
}

// Runs on every `auxtools_init` call (once per world).
#[init(world)]
fn start_world(_: Byond) -> Result<(), String> {
	WORLDS_SEEN.with(|seen| seen.set(seen.get() + 1));
	Ok(())
}

// Runs on every `auxtools_shutdown` call. A kept `Value` is only safe until
// the world shuts down, because kept values are not released automatically and
// dropping one later still calls into BYOND. Clear per-world Rust state here
// too so the next world starts with an empty tag map.
#[shutdown(world)]
fn end_world(_: Byond) {
	SETTINGS.with(|settings| settings.borrow_mut().take());
	TAG_IDS.with(|ids| ids.borrow_mut().clear());
}

#[hook("/proc/remember_settings")]
fn remember_settings(settings: Value) {
	SETTINGS.with(|stored| *stored.borrow_mut() = Some(settings));
	Ok(byond.null())
}

#[hook("/proc/setting")]
fn setting(name: Value) {
	let name = byond.string_ref(name.to_string_lossy()?)?;
	let settings = SETTINGS.with(|stored| stored.borrow().clone());
	match settings {
		Some(settings) => settings.get(&name),
		// Returning `Err(runtime!(...))` makes the DM proc return `null` and
		// passes the message to `/proc/auxtools_stack_trace` if defined.
		None => Err(runtime!("remember_settings() has not been called in this world"))
	}
}

#[hook("/proc/tag_id")]
fn tag_id(tag: Value) {
	let tag = tag.to_string_lossy()?;
	let id = TAG_IDS.with(|ids| {
		let mut ids = ids.borrow_mut();
		let next = ids.len() as u32 + 1;
		*ids.entry(tag).or_insert(next)
	});
	byond.value(id)
}

#[hook("/proc/worlds_seen")]
fn worlds_seen() {
	byond.value(WORLDS_SEEN.with(Cell::get))
}
