//! Computes the Levenshtein edit distance between two strings in Rust and
//! exposes it to DM in two ways: as a plain `call_ext` function with
//! `byond_ffi_fn!`, and as a hook on `/proc/text_distance`.
//!
//! BYOND is 32-bit, so build with a 32-bit target:
//!
//! ```sh
//! cargo build --release --example text_distance --target i686-unknown-linux-gnu
//! # or on Windows:
//! cargo build --release --example text_distance --target i686-pc-windows-msvc
//! ```
//!
//! This produces `libtext_distance.so` on Linux and `text_distance.dll` on
//! Windows under `target/<target>/release/examples/`. In a library of your own,
//! set `[lib] crate-type = ["cdylib"]`.
//!
//! On the DM side, library paths are relative to the world directory
//! (`"./libtext_distance.so"` on Linux and `"text_distance.dll"` on Windows).
//! Call `call_ext(lib, "auxtools_shutdown")()` in `/world/Del()` and before
//! `/world/Reboot()`.
//!
//! ```dm
//! /proc/text_distance(a, b)
//! 	CRASH("text_distance is not loaded")
//!
//! /world/New()
//! 	. = ..()
//! 	world.log << call_ext("./libtext_distance.so", "text_distance")("kitten", "sitting") // "3"
//! 	if(call_ext("./libtext_distance.so", "auxtools_init")() == "SUCCESS")
//! 		world.log << text_distance("flaw", "lawn") // 2
//! ```

use auxtools::*;

// Plain Rust logic shared by both entry points, with no BYOND dependency.
fn levenshtein(a: &str, b: &str) -> usize {
	let b: Vec<char> = b.chars().collect();
	let mut previous: Vec<usize> = (0..=b.len()).collect();
	let mut current = vec![0; b.len() + 1];
	for (i, a_char) in a.chars().enumerate() {
		current[0] = i + 1;
		for (j, b_char) in b.iter().enumerate() {
			let substitution = previous[j] + usize::from(a_char != *b_char);
			current[j + 1] = substitution.min(previous[j + 1] + 1).min(current[j] + 1);
		}
		std::mem::swap(&mut previous, &mut current);
	}
	previous[b.len()]
}

// Exported for direct `call_ext` calls without `auxtools_init`. Arguments
// arrive as `&str` (lossily converted from UTF-8, or `""` when DM passes
// fewer arguments), and the return value is always text ("3", not a number).
// Simplest way to expose a fast native function that takes and returns text.
byond_ffi_fn! {
	fn text_distance(a: &str, b: &str) -> String {
		levenshtein(a, b).to_string()
	}
}

// Replaces the DM proc body after `auxtools_init` succeeds, so DM calls it
// like any proc and gets a real DM number back. Parameters are `Value`s in
// DM argument order (`src`, `usr`, and `args` are also in scope), and the
// body returns a `DMResult` with no return type written.
#[hook("/proc/text_distance")]
fn text_distance_hook(a: Value, b: Value) {
	let distance = levenshtein(&a.to_string_lossy()?, &b.to_string_lossy()?);
	Ok(byond.number(distance as f32))
}
