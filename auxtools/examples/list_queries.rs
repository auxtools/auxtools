//! List helper hooks for DM: `/proc/sum_numbers(list)` totals the numbers in a
//! list and skips other elements, and `/proc/filter_by_var(things, var_name,
//! wanted)` returns a new list of items whose variable `var_name` matches
//! `wanted`.
//!
//! BYOND is 32-bit, so build with a 32-bit target:
//!
//! ```sh
//! cargo build --release --example list_queries --target i686-unknown-linux-gnu
//! # or on Windows:
//! cargo build --release --example list_queries --target i686-pc-windows-msvc
//! ```
//!
//! This produces `liblist_queries.so` on Linux and `list_queries.dll` on
//! Windows under `target/<target>/release/examples/`. In a library of your own,
//! set `[lib] crate-type = ["cdylib"]`.
//!
//! On the DM side, use `"list_queries.dll"` on Windows instead of
//! `"./liblist_queries.so"`, and call `call_ext(lib, "auxtools_shutdown")()` in
//! `/world/Del()` and before `/world/Reboot()`.
//!
//! ```dm
//! /proc/sum_numbers(list)
//! 	CRASH("list_queries is not loaded")
//!
//! /proc/filter_by_var(things, var_name, wanted)
//! 	CRASH("list_queries is not loaded")
//!
//! /datum/item
//! 	var/kind
//!
//! /world/New()
//! 	. = ..()
//! 	if(call_ext("./liblist_queries.so", "auxtools_init")() == "SUCCESS")
//! 		world.log << sum_numbers(list(1, 2, "x", 3.5, null)) // 6.5
//! 		var/datum/item/a = new()
//! 		var/datum/item/b = new()
//! 		var/datum/item/c = new()
//! 		a.kind = "tool"
//! 		c.kind = "tool"
//! 		var/list/tools = filter_by_var(list(a, b, 7, c), "kind", "tool") // list(a, c)
//! ```

use auxtools::*;

#[hook("/proc/sum_numbers")]
fn sum_numbers(list: Value) {
	// `as_list()` returns an error for non-lists, and `?` returns that `Err`
	// from the hook. That does not raise a BYOND runtime error: the DM proc
	// returns `null`, and the message goes to `/proc/auxtools_stack_trace` if
	// defined (with ` HookPath: ` and the hook's path appended).
	let list = list.as_list()?;
	let mut total = 0.0;
	// DM list indices are 1-based.
	for index in 1..=list.len() {
		if let Ok(number) = list.get(index)?.as_number() {
			total += number;
		}
	}
	Ok(Value::from(total))
}

#[hook("/proc/filter_by_var")]
fn filter_by_var(things: Value, var_name: Value, wanted: Value) {
	let things = things.as_list()?;
	// Prefer `byond_string!("name")` for compile-time variable names, since it
	// is cached. A name arriving at runtime needs `StringRef::new`.
	let var_name = StringRef::new(&var_name.as_string()?)?;
	let found = List::new();
	for index in 1..=things.len() {
		let thing = things.get(index)?;
		// Reading a variable on an item that lacks it (such as a number) fails,
		// so `is_ok_and` treats that as no match instead of failing the call.
		// `==` compares `Value` identity (same datum, number, or string, since
		// BYOND keeps one copy of each string), not full DM `==`, so two
		// distinct lists with the same contents are not equal.
		if thing.get(&var_name).is_ok_and(|value| value == wanted) {
			found.append(&thing);
		}
	}
	Ok(Value::from(found))
}
