//! Native Rust library for hooking DM procs and inspecting or modifying a
//! running BYOND world.
//!
//! Supports 32-bit x86 Linux and Windows on BYOND 515 (build 1637 and later)
//! and BYOND 516 (build 1648 and later). Other major versions are refused, and
//! there is no upper build limit. Build 516.1689 is the newest build checked,
//! and newer 516 builds are still attempted.
//!
//! # Setup
//!
//! Build your crate as a 32-bit `cdylib` (`crate-type = ["cdylib"]` under
//! `[lib]`) targeting `i686-unknown-linux-gnu` or `i686-pc-windows-msvc`, and
//! add `auxtools = "4"` under `[dependencies]`. The minimum supported Rust
//! version is 1.88. Because the build compiles C++ and assembly through the
//! `cc` crate, a C++ compiler for the 32-bit target is required.
//!
//! # Example
//!
//! ```no_run
//! use auxtools::*;
//!
//! #[hook("/proc/add_one")]
//! fn add_one(x: Value) {
//! 	Ok(Value::from(x.as_number()? + 1.0))
//! }
//! ```
//!
//! On the DM side, call `auxtools_init` on world startup and
//! `auxtools_shutdown` before reboot or shutdown:
//!
//! ```dm
//! /proc/add_one(x)
//! 	CRASH("mylib is not loaded")
//!
//! /proc/auxtools_stack_trace(msg)
//! 	CRASH(msg)
//!
//! /proc/mylib()
//! 	return world.system_type == MS_WINDOWS ? "mylib.dll" : "./libmylib.so"
//!
//! /world/New()
//! 	var/result = call_ext(mylib(), "auxtools_init")()
//! 	if(result != "SUCCESS")
//! 		world.log << "mylib: [result]"
//! 	. = ..()
//!
//! /world/Reboot()
//! 	call_ext(mylib(), "auxtools_shutdown")()
//! 	. = ..()
//!
//! /world/Del()
//! 	call_ext(mylib(), "auxtools_shutdown")()
//! 	. = ..()
//! ```
//!
//! If a hook returns `Err` or panics, it returns `null` to DM and passes the
//! message to `/proc/auxtools_stack_trace(msg)` when the world defines it.
//! Without that proc, the error is silent.
//!
//! Complete examples live in
//! [`auxtools/examples`](https://github.com/auxtools/auxtools/tree/master/auxtools/examples)
//! on GitHub. Build any example with
//! `cargo build --release --example NAME --target i686-unknown-linux-gnu` and
//! see its top comment for the DM side:
//!
//! - [`text_distance.rs`](https://github.com/auxtools/auxtools/blob/master/auxtools/examples/text_distance.rs):
//!   a native function exposed with [`byond_ffi_fn!`](byond_ffi_fn) and with
//!   [`#[hook]`](macro@hook)
//! - [`list_queries.rs`](https://github.com/auxtools/auxtools/blob/master/auxtools/examples/list_queries.rs):
//!   reading and building lists
//! - [`weak_watchers.rs`](https://github.com/auxtools/auxtools/blob/master/auxtools/examples/weak_watchers.rs):
//!   keeping [`WeakValue`]s across calls
//! - [`world_state.rs`](https://github.com/auxtools/auxtools/blob/master/auxtools/examples/world_state.rs):
//!   state for one world with [`#[init]`](macro@init) and
//!   [`#[shutdown]`](macro@shutdown)
//! - [`error_handling.rs`](https://github.com/auxtools/auxtools/blob/master/auxtools/examples/error_handling.rs):
//!   runtime errors, [`catch_panic`], and
//!   [`#[runtime_handler]`](macro@runtime_handler)
//!
//! # Lifecycle
//!
//! Linking `auxtools` automatically exports `auxtools_init`,
//! `auxtools_shutdown`, and `auxtools_full_shutdown` for DM to call with
//! `call_ext`. Proc hooks work only after `auxtools_init` succeeds.
//! `auxtools_init` returns `SUCCESS` (including when already initialized) or
//! `FAILED (reason)`. A failed `auxtools_init` is final for the process, and
//! every subsequent call returns the same failure text without retrying.
//!
//! `auxtools_shutdown` ends the library's work with the current world, running
//! [`#[shutdown]`](macro@shutdown) callbacks and removing hooks. Call it in
//! `/world/Del` and before `/world/Reboot`, then call `auxtools_init` again in
//! the next world's `/world/New`. `auxtools_full_shutdown` also runs
//! [`#[full_shutdown]`](macro@full_shutdown) callbacks and is intended for
//! when the library may be unloaded. Both shutdown functions return `SUCCESS`
//! or `FAILED (already shut down)`.
//!
//! Libraries injected before a world loads use [`init_on_world_load`] instead.
//!
//! # Thread affinity and lifetimes
//!
//! Access BYOND data only on BYOND's thread (the thread that calls
//! `auxtools_init`) while a world is live, between initialization and
//! shutdown. [`Value`], [`Proc`], [`List`], and [`StringRef`] are neither
//! `Send` nor `Sync`. Most functions do not check thread affinity or
//! initialization state: before the first initialization they call through
//! null function pointers and crash the process, and off BYOND's thread they
//! race BYOND. Only the hook functions (`hooks::hook`, `hooks::unhook`,
//! `Proc::hook`, `Proc::hook_raw`, `Proc::unhook`, `Proc::is_hooked`, and
//! `hooks::clear_hooks`) check and panic.
//! To act from another thread, queue a function with [`at_proc_calls`], which
//! runs it on BYOND's thread at the next proc call.
//!
//! A [`Value`] holds a BYOND reference until it is dropped and is not released
//! automatically at shutdown. Do not keep a [`Value`] past the hook that
//! created it or across shutdown, and drop any stored [`Value`]s in a
//! [`#[shutdown]`](macro@shutdown) callback. Store a [`WeakValue`] instead,
//! which is `Copy`, `Send`, and `Sync` (see [`WeakValue`] for its DM
//! `var/__auxtools_weakref_id` requirement).
//!
//! # Panics
//!
//! Proc hooks, [`byond_ffi_fn!`](byond_ffi_fn) bodies, [`#[init]`](macro@init),
//! [`#[shutdown]`](macro@shutdown), [`#[full_shutdown]`](macro@full_shutdown),
//! [`#[runtime_handler]`](macro@runtime_handler), [`at_proc_calls`] callbacks,
//! and `WorldLoad` callbacks run inside [`catch_panic`] so unwinding panics do
//! not cross into BYOND. [`catch_panic`] catches only unwinding panics, so a
//! library built with `panic = "abort"` ends the world process on any panic.
//!
//! # Build speed
//!
//! Set `opt-level = 3` under `[profile.dev.package.byond-scan]` in your
//! crate's `Cargo.toml`. Without it, dev builds compile `byond-scan`
//! unoptimized and scanning BYOND's code for internal functions (at the first
//! initialization and again after `auxtools_full_shutdown`) takes minutes
//! instead of seconds. The first `Proc::set_bytecode` call in each world scans
//! for additional functions as well. Because Cargo ignores a dependency's own
//! profile settings, your crate must declare this override itself:
//!
//! ```toml
//! [profile.dev.package.byond-scan]
//! opt-level = 3
//! ```

#[cfg_attr(not(feature = "internals"), allow(dead_code))]
mod appearance_tables;
mod byond;
mod byond_ffi;
mod byond_thread;
#[cfg_attr(not(feature = "internals"), allow(dead_code))]
mod bytecode_manager;
#[cfg_attr(not(feature = "internals"), allow(dead_code))]
mod debug;
mod error;
pub mod hooks;
mod init;
#[cfg_attr(not(feature = "internals"), allow(dead_code))]
mod instruction_hook;
mod list;
#[cfg_attr(not(feature = "internals"), allow(dead_code))]
mod pointer;
mod proc;
pub mod raw_types;
#[cfg_attr(not(feature = "internals"), allow(dead_code))]
mod registry;
#[cfg_attr(not(feature = "internals"), allow(dead_code))]
mod runtime_tables;
mod string;
mod string_intern;
mod symbols;
mod value;
mod value_from;
#[cfg_attr(not(feature = "internals"), allow(dead_code))]
mod version;
mod weak_value;

#[cfg(feature = "internals")]
pub mod internals;

#[doc(hidden)]
pub mod __macro_support {
	pub use crate::{
		byond_ffi::{byond_return, parse_args},
		hooks::{CompileTimeHook, RuntimeErrorHook},
		init::{FullInitFunc, FullShutdownFunc, PartialInitFunc, PartialShutdownFunc},
		registry::{address as registry_address, defines as registry_defines},
		string_intern::InternedString
	};
	pub use inventory;

	pub struct Unpinned(());

	pub const unsafe fn unpinned() -> Unpinned {
		Unpinned(())
	}

	inventory::collect!(Unpinned);
}

use std::{
	any::Any,
	sync::{
		atomic::{AtomicBool, AtomicU32, Ordering},
		Mutex, OnceLock
	}
};

/// Registers a `fn()` callback to run during `auxtools_full_shutdown`, after
/// world shutdown completes and detours are disabled.
///
/// Runs on BYOND's thread after `#[shutdown]` callbacks (when the library was
/// still initialized) and immediately before the library may be unloaded,
/// making it the place to stop background threads spawned by the library.
/// Panics are caught and ignored.
pub use auxtools_impl::full_shutdown;
/// Defines a DM proc hook function.
///
/// When given a proc path, installs the hook on the first definition of that
/// proc at every initialization. If the proc does not exist, initialization
/// fails with `could not hook proc PATH: proc not found`. Only the first
/// definition at that path is hooked. Overrides on the same type and on
/// subtypes are separate procs with their own IDs (see `hooks::hook`).
/// Without a path, defines a `ProcHook` function for manual installation with
/// `Proc::hook` or `hooks::hook`.
///
/// Each parameter must be an identifier or `_` typed as `Value` or `&Value`,
/// matching the proc's declaration order. Arguments omitted by the DM caller
/// default to `null`. Omit the return type and return a `DMResult` from the
/// body. `src` (`&Value`), `usr` (`&Value`), and `args` (`Vec<Value>`, padded
/// with `null` to at least the parameter count) are available in scope.
///
/// The generated function is always private to its module regardless of the
/// written visibility, and other attributes on the function are dropped.
///
/// # Examples
///
/// ```no_run
/// # use auxtools::*;
/// #[hook("/mob/proc/on_honked")]
/// fn on_honked(honker: Value) {
/// 	honker.call("laugh", &[])?;
/// 	Ok(Value::NULL)
/// }
/// ```
pub use auxtools_impl::hook;
/// Registers a `fn() -> Result<(), String>` callback to run on BYOND's thread
/// during library initialization.
///
/// Requires either `#[init(full)]` or `#[init(partial)]` (any other argument
/// is a compile error):
///
/// - `full` runs on the first initialization after the library loads and on the
///   first initialization after `auxtools_full_shutdown`, once the proc table
///   is ready and `#[hook("...")]` hooks are installed, before `partial`
///   callbacks.
/// - `partial` runs on every initialization, once per world.
///
/// Execution order among callbacks of the same kind is unspecified. Returning
/// `Err` or panicking (formatted as `panicked: MESSAGE`) fails initialization,
/// causing `auxtools_init` to return `FAILED (message)` to DM. A failed
/// `auxtools_init` is final for the process, and every later call returns the
/// same `FAILED (...)` text without retrying. With `init_on_world_load`, both
/// kinds run during deferred initialization and any failure is passed to
/// `WorldLoad::failed` instead.
///
/// # Examples
///
/// ```no_run
/// use auxtools::*;
///
/// #[init(partial)]
/// fn on_world_start() -> Result<(), String> {
/// 	Ok(())
/// }
///
/// #[shutdown]
/// fn on_world_end() {}
///
/// #[runtime_handler]
/// fn on_runtime(message: &str) {
/// 	eprintln!("{message}");
/// }
/// ```
pub use auxtools_impl::init;
/// Sets whether auxtools pins its DLL in memory on Windows.
///
/// Invoke once at module scope with `pin_dll!(true);` (the default) or
/// `pin_dll!(unsafe false);`. The setting is read when the library first
/// initializes, and this macro has no effect on Linux.
///
/// A pinned DLL stays loaded until the process exits, keeping the DLL file
/// locked while DreamDaemon runs. Plain `pin_dll!(false);` is a compile error,
/// and a crate with `#![forbid(unsafe_code)]` cannot unpin.
///
/// # Safety
///
/// Unpinning with `pin_dll!(unsafe false);` causes `auxtools_full_shutdown` to
/// call `FreeLibrary`. The library must guarantee that none of its code runs
/// afterward:
///
/// - All spawned threads must have stopped before `auxtools_full_shutdown`
///   returns.
/// - No frame of the library may be on any stack when BYOND releases the DLL
///   (for example, a hook running DM code that calls `auxtools_full_shutdown`).
pub use auxtools_impl::pin_dll;
/// Registers a `fn(&str)` callback to receive each BYOND runtime error message
/// on BYOND's thread before BYOND handles it.
///
/// BYOND text macros are stripped from the message, and panics inside the
/// callback are caught. Runtime errors caught internally by auxtools API calls
/// (such as a failed `Value::get`) are not forwarded. Remains active from the
/// first initialization (or from `init_on_world_load`) until
/// `auxtools_full_shutdown`.
pub use auxtools_impl::runtime_handler;
/// Registers a `fn()` callback to run on BYOND's thread on every world
/// shutdown (`auxtools_shutdown`, `auxtools_full_shutdown` while initialized
/// for a world, `shut_down_with_world`, and
/// `shut_down_until_next_world_load`).
///
/// Runs while BYOND data and `byond_string!` strings are still valid, making
/// it the place to drop any `Value`s kept by the library. Panics are caught
/// and ignored.
pub use auxtools_impl::shutdown;
pub use byond::{Byond, ByondCell, ByondUnavailable};
pub use error::{DMResult, Error, ErrorKind};
pub use hooks::{HookFailure, ProcHook, RawProcHook};
use init::{get_init_level, set_init_level, InitLevel};
pub use list::List;
pub use proc::Proc;
pub use raw_types::{procs::ProcId, strings::StringId};
pub use string::StringRef;
pub use value::Value;
pub use weak_value::WeakValue;

#[cfg(windows)]
extern crate winapi;

#[cfg(windows)]
fn pin_dll() -> Result<(), ()> {
	unsafe {
		use winapi::um::libloaderapi::{GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN};
		let mut module = std::ptr::null_mut();

		let unpinned = inventory::iter::<__macro_support::Unpinned>().next().is_some();
		let flags = match unpinned {
			false => GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
			true => GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
		};

		let res = GetModuleHandleExW(flags, pin_dll as *const _, &mut module);

		if res == 0 {
			return Err(());
		}
		FREE_AT_FULL_SHUTDOWN.store(unpinned, Ordering::Relaxed);
	}
	Ok(())
}

#[cfg(windows)]
static FREE_AT_FULL_SHUTDOWN: AtomicBool = AtomicBool::new(false);
#[cfg(unix)]
const fn pin_dll() -> Result<(), ()> {
	Ok(())
}

/// Runs `work` and catches any unwinding panic.
///
/// Returns `Ok` with the return value of `work`, or `Err` with the panic
/// payload (inspectable with [`panic_message`]) if `work` unwinds. A panic
/// that unwinds across an `extern "C"` boundary into BYOND aborts the world
/// process. auxtools already runs hooks and registered callbacks inside
/// `catch_panic`, so use this for a library's own `extern "C"` functions.
///
/// `work` does not require `UnwindSafe` (it is wrapped in
/// `AssertUnwindSafe`), so the caller is responsible for any state left
/// inconsistent by a panic. Only unwinding panics are caught, so a library
/// built with `panic = "abort"` still aborts the process.
///
/// # Examples
///
/// ```no_run
/// if let Err(payload) = auxtools::catch_panic(|| panic!("oops")) {
/// 	eprintln!("{}", auxtools::panic_message(&*payload));
/// }
/// ```
pub fn catch_panic<R>(work: impl FnOnce() -> R) -> Result<R, Box<dyn Any + Send>> {
	std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
}

/// Extracts a human-readable message from a panic payload.
///
/// Pass `&*payload` from the `Err` returned by [`catch_panic`]. Returns the
/// message text when the payload is a `&str` or `String` (as produced by
/// `panic!`), or `"no message"` otherwise.
pub fn panic_message(payload: &(dyn Any + Send)) -> String {
	let message = payload.downcast_ref::<&str>().copied();
	let message = message.or_else(|| payload.downcast_ref::<String>().map(String::as_str));
	message.unwrap_or("no message").to_owned()
}

static INIT_FAILURE: OnceLock<String> = OnceLock::new();

byond_ffi_fn! { auxtools_init(_input) {
	if let Some(failure) = INIT_FAILURE.get() {
		return Some(failure.clone());
	}

	match try_init() {
		Ok(()) => Some("SUCCESS".to_owned()),
		Err(e) => {
			hooks::clear_hooks();
			proc::clear_procs();
			Some(INIT_FAILURE.get_or_init(|| format!("FAILED ({})", e)).clone())
		}
	}
} }

fn try_init() -> Result<(), String> {
	try_init_with(None)
}

fn try_init_with(prepare: Option<fn() -> Result<(), String>>) -> Result<(), String> {
	catch_panic(|| init_with(prepare)).unwrap_or_else(|panic| Err(format!("panicked: {}", panic_message(&*panic))))
}

fn init_with(prepare: Option<fn() -> Result<(), String>>) -> Result<(), String> {
	byond_thread::record()?;
	if get_init_level() == InitLevel::None {
		return Ok(());
	}

	let mut did_full = false;
	let mut did_partial = false;

	if get_init_level() == InitLevel::Full {
		did_full = true;
		init_full()?;
	}

	if get_init_level() == InitLevel::Partial {
		did_partial = true;

		symbols::resolve_partial()?;

		proc::populate_procs();
		bytecode_manager::init();
		string_intern::setup_interned_strings();

		if let Some(prepare) = prepare {
			prepare()?;
		}

		for cthook in inventory::iter::<hooks::CompileTimeHook> {
			hooks::hook(cthook.proc_path, cthook.hook).map_err(|e| format!("could not hook proc {}: {:?}", cthook.proc_path, e))?;
		}
		set_init_level(InitLevel::None);
	}

	if did_full || FULL_INIT_FUNCS_PENDING.swap(false, Ordering::Relaxed) {
		init::run_full_init()?;
	}

	if did_partial {
		init::run_partial_init()?;
	}

	Ok(())
}

fn init_full() -> Result<(), String> {
	version::init()?;
	symbols::resolve_full()?;
	pin_dll().map_err(|()| "could not pin the library in memory".to_owned())?;
	hooks::init().map_err(|_| "could not initialize proc hooking".to_owned())?;
	instruction_hook::init()?;

	set_init_level(InitLevel::Partial);
	Ok(())
}

/// Lifecycle callbacks passed to [`init_on_world_load`].
///
/// All three callbacks are plain function pointers (so a `WorldLoad` can live
/// in a `static`). They are invoked on BYOND's thread during the proc call
/// that completes initialization, and they run again for each subsequent
/// world armed with [`shut_down_until_next_world_load`]:
///
/// - `prepare` runs once the proc lookup table and `byond_string!` strings are
///   ready, before `#[hook("...")]` hooks are installed and before `#[init]`
///   functions run. Returning `Err` or panicking fails initialization.
/// - `ready` runs after initialization succeeds. Panics are caught and ignored.
/// - `failed` receives the error message if initialization fails, after hooks
///   and the proc lookup table have been cleared. Panics are caught and
///   ignored.
pub struct WorldLoad {
	/// Callback invoked once the proc lookup table and `byond_string!` strings
	/// are ready, before `#[hook("...")]` hooks are installed and `#[init]`
	/// functions run.
	///
	/// Returning `Err` or panicking fails initialization.
	pub prepare: fn() -> Result<(), String>,
	/// Callback invoked after initialization succeeds.
	///
	/// Panics are caught and ignored.
	pub ready: fn(),
	/// Callback invoked with the error message when initialization fails.
	///
	/// Runs after hooks and the proc lookup table have been cleared. Panics are
	/// caught and ignored.
	pub failed: fn(&str)
}

static WORLD_LOAD: OnceLock<&'static WorldLoad> = OnceLock::new();
pub(crate) static WORLD_LOAD_PENDING: AtomicBool = AtomicBool::new(false);
static FULL_INIT_FUNCS_PENDING: AtomicBool = AtomicBool::new(false);
static ENDING_WORLD: Mutex<Option<(raw_types::procs::ProcId, runtime_tables::ProcEntryWords)>> = Mutex::new(None);

/// Initializes the library before a world loads, for libraries injected into
/// BYOND rather than initialized through `auxtools_init`.
///
/// Reads the BYOND build, scans BYOND's code to resolve internal functions,
/// and installs detours immediately on the calling thread. The scan is slow
/// in an unoptimized build (see the crate root documentation). The remaining
/// initialization completes on BYOND's thread at the first proc call, before
/// global initialization (ignoring calls BYOND makes while loading the
/// world). If the deferred phase fails, [`WorldLoad`]'s `failed` callback is
/// invoked and no further attempts are made.
///
/// Detour handles are stored in thread-local storage on the calling thread.
/// If `auxtools_full_shutdown` later runs on another thread, it returns an
/// empty string to DM and leaves auxtools detours installed.
///
/// # Errors
///
/// Returns an error if `init_on_world_load` has already been called (even if
/// the first call failed), if the BYOND build is unsupported, if a required
/// BYOND function cannot be found, or if pinning the DLL fails on Windows.
pub fn init_on_world_load(on_load: &'static WorldLoad) -> Result<(), String> {
	if WORLD_LOAD.set(on_load).is_err() {
		return Err("already waiting for the world to load".to_owned());
	}

	init_full()?;

	FULL_INIT_FUNCS_PENDING.store(true, Ordering::Relaxed);
	WORLD_LOAD_PENDING.store(true, Ordering::Relaxed);
	Ok(())
}

/// Shuts down the library for the current world and arms re-initialization
/// for the next world load.
///
/// Intended for worlds that reboot in place, and called on BYOND's thread
/// (in practice from a hook such as `/world/Del`). Runs the same shutdown
/// sequence as `auxtools_shutdown` (`#[shutdown]` callbacks, hook removal,
/// and clearing the proc lookup and [`at_proc_calls`] queue), then waits for
/// a subsequent proc call to run [`WorldLoad`] initialization again. Has no
/// effect unless the library is fully initialized through
/// [`init_on_world_load`].
///
/// When `sentinel_proc` is `None`, re-initialization triggers on the very
/// next proc call, which may still belong to the ending world. When
/// `sentinel_proc` is `Some`, pass a proc that was added after the world
/// loaded so initialization waits until that proc's entry is absent or
/// changed at its ID in BYOND's proc table.
///
/// # Panics
///
/// Panics partway through shutdown (in `hooks::clear_hooks`) if called off
/// BYOND's thread.
pub fn shut_down_until_next_world_load(sentinel_proc: Option<&Proc>) {
	if WORLD_LOAD.get().is_none() || get_init_level() != InitLevel::None {
		return;
	}
	*ENDING_WORLD.lock().unwrap() = sentinel_proc.and_then(|proc| Some((proc.id(), runtime_tables::proc_entry(proc.id())?)));
	shutdown_partial();
	WORLD_LOAD_PENDING.store(true, Ordering::Relaxed);
}

/// Shuts down the library when a world started via [`init_on_world_load`] is
/// ending permanently.
///
/// Call on BYOND's thread. Runs the same shutdown sequence as
/// `auxtools_shutdown` (`#[shutdown]` callbacks, hook removal, and clearing
/// the proc lookup and [`at_proc_calls`] queue) without arming
/// re-initialization. The library remains shut down unless DM explicitly
/// calls `auxtools_init`. Has no effect unless the library is fully
/// initialized through [`init_on_world_load`].
///
/// # Panics
///
/// Panics partway through shutdown (in `hooks::clear_hooks`) if called off
/// BYOND's thread.
pub fn shut_down_with_world() {
	if WORLD_LOAD.get().is_none() || get_init_level() != InitLevel::None {
		return;
	}
	shutdown_partial();
}

pub(crate) static PROC_CALLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[doc(hidden)]
/// Returns a wrapping counter of proc calls, readable from any thread.
///
/// The counter is never reset, including across shutdowns, and serves as a
/// liveness indicator rather than an exact tally. On Linux before build 1664, a
/// call that goes through BYOND's call function is counted a second time when
/// its first instruction executes.
pub fn proc_calls() -> u32 {
	PROC_CALLS.load(Ordering::Relaxed)
}

static PROC_CALL_WORK: Mutex<Vec<fn() -> bool>> = Mutex::new(Vec::new());
pub(crate) static PROC_CALL_WORK_PENDING: AtomicBool = AtomicBool::new(false);

/// Queues `work` to run on BYOND's thread before each proc call until it
/// returns `true`.
///
/// May be called from any thread, making this the mechanism for background
/// threads to run work on BYOND's thread. `work` is a plain function pointer
/// rather than a closure. A panic inside `work` is caught and treated as
/// returning `true`. Callbacks may invoke DM procs and enqueue additional
/// callbacks.
///
/// Work queued before the first initialization waits until auxtools detours
/// are installed, and queued work can run before a pending world-load
/// initialization completes. Every shutdown path clears the queue.
pub fn at_proc_calls(work: fn() -> bool) {
	PROC_CALL_WORK.lock().unwrap().push(work);
	PROC_CALL_WORK_PENDING.store(true, Ordering::Relaxed);
}

static STARTING: Mutex<Option<raw_types::procs::ProcId>> = Mutex::new(None);

#[doc(hidden)]
/// Returns the ID of the proc whose call completed world-load initialization.
///
/// Returns `Some` only while `WorldLoad::ready` is executing, and `None` at all
/// other times (including inside proc hooks). `Proc::from_id` may return `None`
/// for the returned ID if the proc is absent from the proc table.
pub fn starting_call() -> Option<raw_types::procs::ProcId> {
	*STARTING.lock().unwrap()
}

static START_RUNS_NEW: AtomicU32 = AtomicU32::new(u32::MAX);

#[doc(hidden)]
/// Directs the call that triggered world-load initialization to run `proc`'s
/// current bytecode instead of the bytecode it started with.
///
/// Call this from `WorldLoad::ready` (or `WorldLoad::prepare`) after replacing
/// the bytecode of the proc reported by [`starting_call`]. This is only needed
/// on builds where calls bypass the call detour (Linux before build 1664, see
/// `hooks::calls_bypass_detour`), where the frame already exists at its first
/// instruction. On other builds the call has not started yet and runs the
/// current bytecode automatically.
///
/// Because the existing frame keeps its allocated local slots, the replacement
/// bytecode must not require more locals than the original frame has. Has no
/// effect if called outside world-load initialization or with a different proc
/// ID.
pub fn start_runs_new_code(proc: raw_types::procs::ProcId) {
	START_RUNS_NEW.store(proc.0, Ordering::Relaxed);
}

pub(crate) fn on_proc_call(proc: raw_types::procs::ProcId, src: raw_types::values::ValueTag) -> bool {
	PROC_CALLS.store(PROC_CALLS.load(Ordering::Relaxed).wrapping_add(1), Ordering::Relaxed);
	if PROC_CALL_WORK_PENDING.load(Ordering::Relaxed) {
		let work = std::mem::take(&mut *PROC_CALL_WORK.lock().unwrap());
		let waiting: Vec<_> = work.into_iter().filter(|&work| !catch_panic(work).unwrap_or(true)).collect();
		let mut queue = PROC_CALL_WORK.lock().unwrap();
		queue.extend(waiting);
		PROC_CALL_WORK_PENDING.store(!queue.is_empty(), Ordering::Relaxed);
	}

	if !WORLD_LOAD_PENDING.load(Ordering::Relaxed) {
		return false;
	}
	if src == raw_types::values::ValueTag::InitVarRecorder {
		return false;
	}
	{
		let mut ending = ENDING_WORLD.lock().unwrap();
		if let Some((id, entry)) = *ending {
			if runtime_tables::proc_entry(id) == Some(entry) {
				return false;
			}
		}
		*ending = None;
	}
	WORLD_LOAD_PENDING.store(false, Ordering::Relaxed);
	let Some(on_load) = WORLD_LOAD.get() else {
		return false;
	};

	START_RUNS_NEW.store(u32::MAX, Ordering::Relaxed);
	match try_init_with(Some(on_load.prepare)) {
		Ok(()) => {
			*STARTING.lock().unwrap() = Some(proc);
			let _ = catch_panic(on_load.ready);
			*STARTING.lock().unwrap() = None;
		}
		Err(e) => {
			hooks::clear_hooks();
			proc::clear_procs();
			let _ = catch_panic(|| (on_load.failed)(&e));
		}
	}
	START_RUNS_NEW.swap(u32::MAX, Ordering::Relaxed) == proc.0
}

byond_ffi_fn! { auxtools_shutdown(_input) {
	if get_init_level() != InitLevel::None {
		return Some("FAILED (already shut down)".to_owned())
	};
	shutdown_partial();
	Some("SUCCESS".to_owned())
} }

fn shutdown_partial() {
	PROC_CALL_WORK.lock().unwrap().clear();
	PROC_CALL_WORK_PENDING.store(false, Ordering::Relaxed);
	init::run_partial_shutdown();
	string_intern::destroy_interned_strings();
	bytecode_manager::shutdown();
	debug::clear_local_names();
	runtime_tables::reset();

	hooks::clear_hooks();
	proc::clear_procs();

	unsafe {
		raw_types::funcs::VARIABLE_NAME_ENTRIES = std::ptr::null();
		raw_types::funcs::VARIABLE_NAME_COUNT = std::ptr::null();
	}

	set_init_level(InitLevel::Partial);
}

byond_ffi_fn! { auxtools_full_shutdown(_input) {
	if get_init_level() == InitLevel::Full {
		return Some("FAILED (already shut down)".to_owned())
	};
	if get_init_level() == InitLevel::None {
		shutdown_partial();
	}
	hooks::shutdown();
	set_init_level(InitLevel::Full);
	init::run_full_shutdown();

	#[cfg(windows)]
	if FREE_AT_FULL_SHUTDOWN.swap(false, Ordering::Relaxed) {
		unsafe {
			use winapi::um::libloaderapi::{
				FreeLibrary, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
				GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
			};
			let mut module = std::ptr::null_mut();

			let get_handle_res = GetModuleHandleExW(
				GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
				auxtools_full_shutdown as *const _,
				&mut module,
			);

			if get_handle_res == 0 {
				return Some("FAILED (could not unpin the library from memory)".to_owned())
			}

			FreeLibrary(module);
		}
	};
	Some("SUCCESS".to_owned())
} }
