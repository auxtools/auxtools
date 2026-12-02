//! Holds weak references to DM datums across calls. `/proc/watch(datum)`
//! registers a datum, and `/proc/notify_watchers(message)` calls
//! `on_notify(message)` on every registered datum that still exists, dropping
//! deleted ones and returning how many were notified.
//!
//! BYOND is 32-bit, so build with a 32-bit target:
//!
//! ```sh
//! cargo build --release --example weak_watchers --target i686-unknown-linux-gnu
//! # or on Windows:
//! cargo build --release --example weak_watchers --target i686-pc-windows-msvc
//! ```
//!
//! This produces `libweak_watchers.so` on Linux and `weak_watchers.dll` on
//! Windows under `target/<target>/release/examples/`. In a library of your own,
//! set `[lib] crate-type = ["cdylib"]`.
//!
//! On the DM side, use `"weak_watchers.dll"` on Windows instead of
//! `"./libweak_watchers.so"`, and call `call_ext(lib, "auxtools_shutdown")()`
//! in `/world/Del()` and before `/world/Reboot()`. Watched datum types must
//! declare `var/__auxtools_weakref_id`. Because weak references do not keep a
//! datum alive, the world must hold its own reference to any watcher it wants
//! notified. Deleted or unreferenced datums stop being notified and are
//! dropped on the next `notify_watchers` call.
//!
//! ```dm
//! /proc/watch(datum)
//! 	CRASH("weak_watchers is not loaded")
//!
//! /proc/notify_watchers(message)
//! 	CRASH("weak_watchers is not loaded")
//!
//! /datum/watcher
//! 	var/__auxtools_weakref_id
//! 	proc/on_notify(message)
//! 		world.log << "[src] heard [message]"
//!
//! var/global/datum/watcher/watcher
//!
//! /world/New()
//! 	. = ..()
//! 	if(call_ext("./libweak_watchers.so", "auxtools_init")() == "SUCCESS")
//! 		watcher = new
//! 		watch(watcher)
//! 		notify_watchers("hello")
//! ```

use std::sync::Mutex;

use auxtools::*;

// A `Value` must not be kept past the hook that produced it and is neither
// `Send` nor `Sync`. `WeakValue` is `Copy`, `Send`, and `Sync`, so it can live
// in a `static`.
static WATCHERS: Mutex<Vec<WeakValue>> = Mutex::new(Vec::new());

#[hook("/proc/watch")]
fn watch(datum: Value) {
	// Requires `var/__auxtools_weakref_id` on the datum's type so `downgrade()`
	// can store an ID there.
	let watcher = datum.downgrade()?;
	WATCHERS.lock().unwrap().push(watcher);
	Ok(byond.null())
}

#[hook("/proc/notify_watchers")]
fn notify_watchers(message: Value) {
	// Take the list out and drop the lock before calling DM code. `on_notify`
	// can call back into this library (for example `watch()`), and holding the
	// mutex across the call would deadlock.
	let watchers = std::mem::take(&mut *WATCHERS.lock().unwrap());
	let mut alive = Vec::new();
	for watcher in watchers {
		// Returns `None` once the datum is deleted, dropping it from `alive`.
		if let Some(datum) = watcher.upgrade(byond) {
			let _ = datum.call("on_notify", (&message,));
			alive.push(watcher);
		}
	}
	let notified = alive.len();
	WATCHERS.lock().unwrap().extend(alive);
	Ok(byond.number(notified as f32))
}

// Clear registered watchers on shutdown, since they belong to the ending world.
#[shutdown(world)]
fn forget_watchers(_: Byond) {
	WATCHERS.lock().unwrap().clear();
}
