use std::result;

use crate::value::Value;

/// An error returned by auxtools API calls and proc hooks.
///
/// Implements `Display` (writing `message`) and `std::error::Error`, so `?`
/// converts it into `Box<dyn std::error::Error>`.
///
/// When a [`crate::hook`] function returns `Err(Runtime)`, the hooked proc
/// returns `null` without raising a BYOND runtime error. If the world defines
/// `/proc/auxtools_stack_trace`, auxtools calls it with `message` followed by
/// ` HookPath: ` and the hooked proc's path.
#[derive(Debug)]
pub struct Runtime {
	/// The error message.
	pub message: String
}

impl std::fmt::Display for Runtime {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str(&self.message)
	}
}

impl std::error::Error for Runtime {}

impl Runtime {
	/// Creates a `Runtime` with the given `message`, without formatting.
	///
	/// See [`runtime!`](crate::runtime!) for a shorthand that also supports
	/// format arguments.
	pub fn new<S: Into<String>>(message: S) -> Self {
		Self { message: message.into() }
	}
}

/// Constructs a [`Runtime`] error.
///
/// Passes a single argument directly to [`Runtime::new`] without formatting,
/// so `runtime!("x is {x}")` keeps the braces literally. Pass additional
/// arguments to format with `format!` (for example, `runtime!("x is {}", x)`).
#[macro_export]
macro_rules! runtime {
	($fmt:expr) => {
		$crate::Runtime::new($fmt)
	};
	($fmt: expr, $( $args:expr ),*) => {
		$crate::Runtime::new(format!( $fmt, $( $args, )* ))
	};
}

/// Result type for BYOND operations and proc hooks.
///
/// Aliases `Result<T, Runtime>` with [`Runtime`] as the error type and
/// [`Value`] as the default `T`. Returned by most calls into BYOND and by all
/// `#[hook]` functions.
pub type DMResult<T = Value> = result::Result<T, Runtime>;
