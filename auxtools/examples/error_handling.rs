//! Reports bad input from a hook through `/proc/auxtools_stack_trace`, isolates
//! panics from code you do not control, and logs BYOND runtime errors.
//! `/proc/turf_at("x,y,z")` parses three coordinates and returns that turf,
//! `/proc/ratios(pairs)` divides each `list(numerator, denominator)` while
//! turning per-pair panics into `null`, and `#[runtime_handler]` observes BYOND
//! runtime errors before BYOND handles them.
//!
//! BYOND is 32-bit, so build with a 32-bit target:
//!
//! ```sh
//! cargo build --release --example error_handling --target i686-unknown-linux-gnu
//! # or on Windows:
//! cargo build --release --example error_handling --target i686-pc-windows-msvc
//! ```
//!
//! This produces `liberror_handling.so` on Linux and `error_handling.dll` on
//! Windows under `target/<target>/release/examples/`. In a library of your own,
//! set `[lib] crate-type = ["cdylib"]`.
//!
//! On the DM side, use `"error_handling.dll"` on Windows instead of
//! `"./liberror_handling.so"`, and call `call_ext(lib, "auxtools_shutdown")()`
//! in `/world/Del()` and before `/world/Reboot()`. When a hook returns `Err`,
//! BYOND raises no runtime error: the proc returns `null`, nothing appears in
//! BYOND's runtime log, and DM's `try`/`catch` catches nothing. Instead,
//! auxtools passes the message (from hook errors and uncaught panics) to
//! `/proc/auxtools_stack_trace(msg)` if defined, with ` HookPath: ` and the
//! hook's path appended.
//!
//! ```dm
//! /proc/auxtools_stack_trace(msg)
//! 	world.log << "error: [msg]"
//!
//! /proc/turf_at(coordinates)
//! 	CRASH("error_handling is not loaded")
//!
//! /proc/ratios(pairs)
//! 	CRASH("error_handling is not loaded")
//!
//! /world/New()
//! 	maxx = 5
//! 	maxy = 5
//! 	maxz = 1
//! 	. = ..()
//! 	if(call_ext("./liberror_handling.so", "auxtools_init")() == "SUCCESS")
//! 		world.log << (turf_at("2, 3, 1") == locate(2, 3, 1))
//! 		var/list/out = ratios(list(list(1, 2), list(1, 0), list(3, 3))) // list(0.5, null, 1)
//! ```

use auxtools::*;

#[hook("/proc/turf_at")]
fn turf_at(coordinates: Value) {
	let text = coordinates.to_string_lossy()?;
	let parts: Vec<&str> = text.split(',').map(str::trim).collect();
	let [x, y, z] = parts.as_slice() else {
		// `runtime!` formats like `format!` with two or more arguments, and
		// leaves `{}` literal with one argument. Returning `Err` raises no
		// BYOND runtime error (nothing is logged by BYOND and `try`/`catch`
		// catches nothing): the DM proc returns `null`, and the message goes
		// to `/proc/auxtools_stack_trace(msg)` if the world defines it.
		return Err(runtime!("expected \"x,y,z\", got {:?}", text));
	};
	// `?` on a `DMResult` passes `Err(runtime!(...))` straight up.
	// `Value::turf` also returns an error if a coordinate is outside the map
	// (including `0`).
	let parse = |part: &str| part.parse::<u32>().map_err(|error| runtime!("bad coordinate {:?}: {}", part, error));
	byond.turf(parse(x)?, parse(y)?, parse(z)?)
}

// Stands in for a library function you do not control that panics on bad input.
fn ratio(numerator: f32, denominator: f32) -> f32 {
	assert!(denominator != 0.0, "division by zero");
	numerator / denominator
}

#[hook("/proc/ratios")]
fn ratios(pairs: Value) {
	let pairs = pairs.as_list()?;
	let results = byond.new_list()?;
	let mut failures = Vec::new();
	let (first, second) = (ListIndex::new(1).unwrap(), ListIndex::new(2).unwrap());
	for (index, pair) in pairs.iter().enumerate() {
		let pair = pair.as_list()?;
		let numerator = pair.get(first)?.as_number()?;
		let denominator = pair.get(second)?.as_number()?;
		// `catch_panic` isolates one pair's panic so the remaining pairs still
		// run, and `panic_message` gets the text for the log. Without it, the
		// hook's own panic handler would fail the whole call. Rust's panic hook
		// still prints the panic to standard error.
		match catch_panic(|| ratio(numerator, denominator)) {
			Ok(result) => results.append(result)?,
			Err(payload) => {
				results.append(())?;
				failures.push(format!("pair {}: {}", index + 1, panic_message(&*payload)));
			}
		}
	}
	if !failures.is_empty() {
		eprintln!("ratios: {}", failures.join("; "));
	}
	Ok(results.into())
}

// Receives every BYOND runtime error message before BYOND handles it. A real
// server can send the message to its own log instead of standard error.
#[runtime_handler]
fn log_runtime(_: Byond, message: &str) {
	eprintln!("BYOND runtime: {message}");
}
