use std::{
	cell::{Cell, OnceCell},
	fmt,
	marker::PhantomData,
	mem::ManuallyDrop
};

use crate::{
	byond_thread,
	init::{get_init_level, InitLevel},
	DMResult, Error, ErrorKind
};

/// A token proving that code is running on BYOND's thread after auxtools'
/// library initialization has succeeded.
///
/// Holding a `Byond` guarantees two things: the current thread is the one that
/// ran auxtools' initialization, and library initialization (finding BYOND's
/// functions and installing auxtools' detours) succeeded. Running
/// `auxtools_full_shutdown` does not end that guarantee. [`Byond::try_new`]
/// refuses afterward, but a token can still exist (for example, in
/// `#[shutdown(library)]` callbacks), and from then on calls into BYOND that
/// read or modify values return `Err` instead of reaching BYOND.
///
/// A token does not guarantee a live world. Between worlds, `byond_string!`
/// names fail with [`ErrorKind::NoWorld`](crate::ErrorKind::NoWorld), hooking
/// fails with `HookFailure::NoWorld`, and proc lookups return `None` or an
/// empty `Vec`.
///
/// `Byond` is zero-sized, `Copy`, and neither `Send` nor `Sync`, so it cannot
/// leave BYOND's thread. Call [`Byond::try_new`] to obtain one.
///
/// ```compile_fail
/// fn assert_send<T: Send>() {}
/// assert_send::<auxtools::Byond>();
/// ```
#[derive(Clone, Copy)]
pub struct Byond {
	_not_send: PhantomData<*mut ()>
}

/// Error returned by [`Byond::try_new`] when a [`Byond`] token is unavailable.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ByondUnavailable {
	/// The current thread is not BYOND's thread.
	OffThread,
	/// The library has not been initialized, or `auxtools_full_shutdown` has
	/// run since.
	NotInitialized
}

impl fmt::Display for ByondUnavailable {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(match self {
			Self::OffThread => "not on BYOND's thread",
			Self::NotInitialized => "auxtools is not initialized"
		})
	}
}

impl std::error::Error for ByondUnavailable {}

impl Byond {
	/// Returns a `Byond` if the current thread is BYOND's thread and auxtools
	/// is initialized.
	///
	/// # Errors
	///
	/// Returns [`ByondUnavailable::NotInitialized`] before auxtools' first
	/// initialization and after `auxtools_full_shutdown`, and
	/// [`ByondUnavailable::OffThread`] on any other thread.
	pub fn try_new() -> Result<Byond, ByondUnavailable> {
		if get_init_level() == InitLevel::Full || !byond_thread::recorded() {
			return Err(ByondUnavailable::NotInitialized);
		}
		if !byond_thread::on_it() {
			return Err(ByondUnavailable::OffThread);
		}
		Ok(Byond { _not_send: PhantomData })
	}

	/// Returns a `Byond` without checking thread affinity or initialization
	/// state.
	///
	/// # Safety
	///
	/// The caller must be on BYOND's thread, and auxtools' library
	/// initialization must have succeeded (auxtools may have been shut down
	/// since).
	pub const unsafe fn new_unchecked() -> Byond {
		Byond { _not_send: PhantomData }
	}
}

/// A container for state accessible only from BYOND's thread.
///
/// The function passed to [`ByondCell::new`] creates the inner value on the
/// first call to [`ByondCell::get`]. Because `get` requires a [`Byond`] token,
/// the value is created and accessed only on BYOND's thread. `ByondCell<T>` is
/// therefore `Sync` for any `T` and can live directly in a `static` without
/// `thread_local!`, even when `T` is neither `Send` nor `Sync`. Wrap mutable
/// state in a `Cell` or `RefCell`.
///
/// If a non-`static` `ByondCell` is dropped on BYOND's thread, it drops its
/// inner value. If dropped on any other thread, it leaks the value instead so
/// a non-`Send` value is never dropped off BYOND's thread.
///
/// # Examples
///
/// ```no_run
/// use std::cell::Cell;
///
/// use auxtools::*;
///
/// static CALLS: ByondCell<Cell<u32>> = ByondCell::new(|| Cell::new(0));
///
/// fn count_call(byond: Byond) -> DMResult<u32> {
/// 	let calls = CALLS.get(byond)?;
/// 	calls.set(calls.get() + 1);
/// 	Ok(calls.get())
/// }
/// ```
pub struct ByondCell<T> {
	value: OnceCell<ManuallyDrop<T>>,
	initializing: Cell<bool>,
	init: fn() -> T
}

unsafe impl<T> Sync for ByondCell<T> {}

impl<T> ByondCell<T> {
	/// Creates an empty `ByondCell` that calls `init` on the first `get`.
	pub const fn new(init: fn() -> T) -> Self {
		Self {
			value: OnceCell::new(),
			initializing: Cell::new(false),
			init
		}
	}

	/// Returns a reference to the value, calling `init` on the first call.
	///
	/// # Errors
	///
	/// Returns [`ErrorKind::ReentrantInit`] if `init` is still running, which
	/// happens when `init` re-enters `get` on the same cell directly or through
	/// DM code that calls back into the library.
	pub fn get(&self, _: Byond) -> DMResult<&T> {
		if let Some(value) = self.value.get() {
			return Ok(value);
		}
		if self.initializing.replace(true) {
			return Err(Error::new(
				ErrorKind::ReentrantInit,
				"cannot access ByondCell while its initializer is running"
			));
		}
		let running = Initializing(&self.initializing);
		let value = (self.init)();
		drop(running);
		Ok(self.value.get_or_init(|| ManuallyDrop::new(value)))
	}
}

struct Initializing<'a>(&'a Cell<bool>);

impl Drop for Initializing<'_> {
	fn drop(&mut self) {
		self.0.set(false);
	}
}

impl<T> Drop for ByondCell<T> {
	fn drop(&mut self) {
		if let Some(value) = self.value.get_mut() {
			if byond_thread::on_it() {
				unsafe { ManuallyDrop::drop(value) };
			}
		}
	}
}
