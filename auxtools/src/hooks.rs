//! Runtime installation and removal of DM proc hooks.
//!
//! Use [`hook`] to hook a proc by path, [`unhook`] to remove a hook, and
//! `clear_hooks` to remove all hooks installed by this library. To hook a
//! specific definition by proc ID, use `Proc::hook`, or `Proc::hook_raw` for a
//! raw hook that works on BYOND's values directly. Most libraries use the
//! [`#[hook]`](macro@crate::hook) attribute macro instead, which installs its
//! hook automatically at every initialization.
//!
//! `HookFailure`, `ProcHook`, and `RawProcHook` are also re-exported at the
//! crate root.

use std::{
	cell::RefCell,
	ffi::{c_void, CStr},
	os::raw::c_char,
	rc::Rc
};

use retour::RawDetour;

use super::{proc::Proc, raw_types, value::Value};
use crate::{byond_thread, DMResult};

#[doc(hidden)]
pub struct CompileTimeHook {
	pub proc_path: &'static str,
	pub hook: ProcHook
}

inventory::collect!(CompileTimeHook);

#[doc(hidden)]
pub struct RuntimeErrorHook(pub fn(&str));
inventory::collect!(RuntimeErrorHook);

extern "C" {
	static mut call_proc_by_id_original: *const c_void;

	static mut runtime_original: *const c_void;
	fn runtime_hook(error: *const c_char);

	static runtime_intercepted: bool;
	static mut runtime_detour_enabled: bool;

	fn call_proc_by_id_hook_trampoline(
		usr: raw_types::values::Value,
		proc_type: u32,
		proc_id: raw_types::procs::ProcId,
		override_depth: u32,
		src: raw_types::values::Value,
		args: *mut raw_types::values::Value,
		args_count_l: usize,
		callback: u32,
		callback_value: u32
	) -> raw_types::values::Value;
}

struct Detours {
	pub runtime_detour: Option<RawDetour>,
	pub call_proc_detour: Option<RawDetour>
}

impl Detours {
	pub const fn new() -> Self {
		Self {
			runtime_detour: None,
			call_proc_detour: None
		}
	}
}

thread_local!(static DETOURS: RefCell<Detours> = const { RefCell::new(Detours::new()) });

/// Reasons installing a proc hook can fail.
///
/// Implements `Display` and `std::error::Error`. Both `Display` and `Debug`
/// format each variant as a human-readable message (such as `"proc not found"`)
/// used in initialization errors.
#[non_exhaustive]
pub enum HookFailure {
	/// No proc exists at the given path.
	///
	/// Also returned by `hooks::hook` when the library is not initialized for
	/// the current world, because the proc lookup table is empty after
	/// shutdown. Formats as `proc not found` with `Debug`.
	ProcNotFound,
	/// This library already has a hook installed on that proc ID.
	///
	/// Applies to hooks of both kinds: those installed via `hooks::hook`,
	/// `Proc::hook`, or `#[hook("...")]`, and raw hooks installed via
	/// `Proc::hook_raw`. Hooks installed by other auxtools libraries in the
	/// same world are not detected. Formats as `proc is already hooked` with
	/// `Debug`.
	AlreadyHooked,
	/// Proc calls on this BYOND build do not pass through the call detour, so a
	/// raw hook could not run.
	///
	/// Returned by `Proc::hook_raw` on Linux BYOND builds before `516.1664`.
	/// Other hooks still run on those builds, from the frame BYOND has already
	/// set up, which owns the arguments a raw hook would release.
	/// Formats as `proc calls bypass the call detour on this BYOND build` with
	/// `Debug`.
	CallsBypassDetour
}

impl std::fmt::Debug for HookFailure {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			Self::ProcNotFound => write!(f, "proc not found"),
			Self::AlreadyHooked => write!(f, "proc is already hooked"),
			Self::CallsBypassDetour => write!(f, "proc calls bypass the call detour on this BYOND build")
		}
	}
}

impl std::fmt::Display for HookFailure {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		std::fmt::Debug::fmt(self, f)
	}
}

impl std::error::Error for HookFailure {}

pub(crate) fn init() -> Result<(), String> {
	unsafe {
		let runtime_hook = RawDetour::new(raw_types::funcs::runtime_byond as *const (), runtime_hook as *const ()).unwrap();

		runtime_hook.enable().unwrap();
		runtime_original = runtime_hook.trampoline() as *const () as *const c_void;
		runtime_detour_enabled = true;

		let call_hook = RawDetour::new(raw_types::funcs::call_proc_by_id_byond as *const (), call_proc_by_id_entry as *const ()).unwrap();

		call_hook.enable().unwrap();
		call_proc_by_id_original = call_hook.trampoline() as *const () as *const c_void;

		DETOURS.with(|detours_cell| {
			let mut detours = detours_cell.borrow_mut();
			detours.runtime_detour = Some(runtime_hook);
			detours.call_proc_detour = Some(call_hook);
		});
	}
	Ok(())
}

pub(crate) fn shutdown() {
	unsafe {
		DETOURS.with(|detours_cell| {
			let detours = detours_cell.borrow();
			let runtime_hook = detours.runtime_detour.as_ref().unwrap();
			let call_proc_hook = detours.call_proc_detour.as_ref().unwrap();
			runtime_hook.disable().unwrap();
			runtime_detour_enabled = false;
			call_proc_hook.disable().unwrap();
		});
	}
}

/// Function signature for a DM proc hook, receiving `src`, `usr`, and the call
/// arguments.
///
/// Used with [`hooks::hook`](crate::hooks::hook) and [`Proc::hook`]. While a
/// proc is hooked, every call invokes the hook on BYOND's thread in place of
/// the proc's DM bytecode. `src` and `usr` may be `null`. Returning
/// `Ok(value)` sets the proc's return value. Returning `Err` or panicking
/// (caught and formatted as `panicked: MESSAGE`) returns `null` to DM without
/// raising a BYOND runtime error. If the world defines
/// `/proc/auxtools_stack_trace`, the hook passes `MESSAGE HookPath: PATH` to
/// it, using the hooked proc's normalized path (`/proc/` and `/verb/`
/// removed).
///
/// Unlike the [`#[hook]`](macro@crate::hook) attribute, `args` holds the
/// unpadded argument list provided by BYOND and is not padded with `null` to
/// match the proc's parameter count. Invoking the hooked proc from inside its
/// own hook re-enters the hook.
pub type ProcHook = fn(&Value, &Value, Vec<Value>) -> DMResult;

/// Function signature for a raw proc hook, receiving `out`, `call_proc_by_id`'s
/// own arguments (`src`, `usr`, `args`, `arg_count`, `proc_type`, and
/// `override_depth`), and the ID of the proc being called.
///
/// Used with [`Proc::hook_raw`]. Return `1` if the hook handled the call.
/// Before returning `1`, the hook must write a value into `out` that owns one
/// BYOND reference (numbers need none), and release each of the `arg_count`
/// arguments at `args` once, for example with
/// `raw_types::funcs::dec_ref_count`, as BYOND's own `call_proc_by_id` does. If
/// the caller passed a callback or set the discard bit (`0x04`) in `proc_type`,
/// auxtools runs any callback and then releases the result, so a raw `New()`
/// hook run by a `new` statement does not leak it.
///
/// Return any other value to have BYOND run the proc's DM code instead, without
/// writing `out` or releasing anything. BYOND's original `call_proc_by_id` then
/// receives the same arguments and consumes them.
///
/// A call with the arglist bit (`0x08`) set in `proc_type` reaches the hook
/// with the arguments BYOND has not expanded yet: `args` holds the list that
/// `arglist()` was given. A hook that does not expand it itself should return
/// `0` for such a call.
///
/// To write a [`crate::Value`] into `out`, copy it with [`Value::raw`] and
/// `std::mem::forget` the `Value`, which moves its reference into `out`.
/// auxtools does not catch panics in a raw hook.
pub type RawProcHook = unsafe extern "C" fn(
	out: *mut raw_types::values::Value,
	src: raw_types::values::Value,
	usr: raw_types::values::Value,
	args: *const raw_types::values::Value,
	arg_count: u32,
	proc_type: u32,
	override_depth: u32,
	proc_id: raw_types::procs::ProcId
) -> u8;

struct GameThreadOnly<T>(T);

unsafe impl<T> Sync for GameThreadOnly<T> {}

#[derive(Clone)]
enum Hook {
	Managed(ProcHook, Rc<str>),
	Raw(RawProcHook)
}

static PROC_HOOKS: GameThreadOnly<RefCell<Vec<Option<Hook>>>> = GameThreadOnly(RefCell::new(Vec::new()));

static mut HOOKED_LOW_WORDS: [u8; 0x10000] = [0; 0x10000];

#[cfg(unix)]
const PROC_ID_ARGUMENT: usize = 0x14;
#[cfg(windows)]
const PROC_ID_ARGUMENT: usize = 0x10;

#[cfg(unix)]
#[unsafe(naked)]
unsafe extern "C" fn call_proc_by_id_entry() {
	core::arch::naked_asm!(
		"cmp byte ptr [{work}], 0",
		"jne 2f",
		"cmp byte ptr [{load}], 0",
		"jne 2f",
		"cmp byte ptr [{intercepted}], 0",
		"jne 2f",
		"movzx eax, word ptr [esp + {proc_id}]",
		"cmp byte ptr [{hooked} + eax], 0",
		"jne 2f",
		"inc dword ptr [{calls}]",
		"push ebp",
		"push ebx",
		"push esi",
		"push edi",
		"sub esp, 12",
		".rept 12",
		"push dword ptr [esp + 76]",
		".endr",
		"call dword ptr [{original}]",
		"add esp, 56",
		"pop edi",
		"pop esi",
		"pop ebx",
		"pop ebp",
		"ret 4",
		"2:",
		"jmp {trampoline}",
		work = sym crate::PROC_CALL_WORK_PENDING,
		load = sym crate::WORLD_LOAD_PENDING,
		intercepted = sym runtime_intercepted,
		proc_id = const PROC_ID_ARGUMENT,
		hooked = sym HOOKED_LOW_WORDS,
		calls = sym crate::PROC_CALLS,
		original = sym call_proc_by_id_original,
		trampoline = sym call_proc_by_id_hook_trampoline
	)
}

#[cfg(windows)]
#[unsafe(naked)]
unsafe extern "C" fn call_proc_by_id_entry() {
	core::arch::naked_asm!(
		"cmp byte ptr [{work}], 0",
		"jne 2f",
		"cmp byte ptr [{load}], 0",
		"jne 2f",
		"cmp byte ptr [{intercepted}], 0",
		"jne 2f",
		"movzx eax, word ptr [esp + {proc_id}]",
		"cmp byte ptr [{hooked} + eax], 0",
		"jne 2f",
		"inc dword ptr [{calls}]",
		"jmp dword ptr [{original}]",
		"2:",
		"jmp {trampoline}",
		work = sym crate::PROC_CALL_WORK_PENDING,
		load = sym crate::WORLD_LOAD_PENDING,
		intercepted = sym runtime_intercepted,
		proc_id = const PROC_ID_ARGUMENT,
		hooked = sym HOOKED_LOW_WORDS,
		calls = sym crate::PROC_CALLS,
		original = sym call_proc_by_id_original,
		trampoline = sym call_proc_by_id_hook_trampoline
	)
}

pub(crate) fn mark_low_word(id: raw_types::procs::ProcId) {
	unsafe {
		let count = &mut HOOKED_LOW_WORDS[id.0 as usize & 0xFFFF];
		*count = count.saturating_add(1);
	}
}

pub(crate) fn unmark_low_word(id: raw_types::procs::ProcId) {
	unsafe {
		let count = &mut HOOKED_LOW_WORDS[id.0 as usize & 0xFFFF];
		if *count != u8::MAX {
			*count -= 1;
		}
	}
}

fn hook_at(id: raw_types::procs::ProcId) -> Option<Hook> {
	PROC_HOOKS.0.borrow().get(id.0 as usize).cloned().flatten()
}

fn hook_by_id(id: raw_types::procs::ProcId, hook: Hook) -> Result<(), HookFailure> {
	let mut hooks = PROC_HOOKS.0.borrow_mut();
	let index = id.0 as usize;
	if index >= hooks.len() {
		hooks.resize(index + 1, None);
	}
	if hooks[index].is_some() {
		return Err(HookFailure::AlreadyHooked);
	}
	hooks[index] = Some(hook);
	mark_low_word(id);
	Ok(())
}

fn unhook_by_id(id: raw_types::procs::ProcId) -> bool {
	let removed = PROC_HOOKS.0.borrow_mut().get_mut(id.0 as usize).and_then(Option::take).is_some();
	if removed {
		unmark_low_word(id);
	}
	removed
}

/// Removes all proc hooks installed by this library, including those
/// registered with `#[hook("...")]` and raw hooks.
///
/// Called automatically during shutdown and on a failed initialization. Hooks
/// registered with `#[hook("...")]` are installed again at the next
/// initialization. Other hooks are not: install them again for each world. The
/// hook table is unsynchronized, so this function may only be called on BYOND's
/// thread.
///
/// # Panics
///
/// Panics if called off BYOND's thread or before this library's first
/// initialization.
pub fn clear_hooks() {
	byond_thread::assert_on_it("clear_hooks");
	*PROC_HOOKS.0.borrow_mut() = Vec::new();
	unsafe {
		HOOKED_LOW_WORDS.fill(0);
	}
}

/// Installs `hook` on the first definition (override ID 0) of the proc at
/// `path`.
///
/// Accepts proc paths in the same format as [`Proc::find`]. Only that single
/// definition is hooked. Later overrides on the same type and overrides on
/// subtypes are separate procs with their own IDs, so a call reaches this
/// hook only when DM runs that definition (for example through `..()`). Use
/// `Proc::overrides` or `Proc::find_override` with [`Proc::hook`] to hook
/// other definitions.
///
/// The hook remains active until [`unhook`], [`Proc::unhook`], or shutdown
/// removes it, and must be re-installed for each new world. Use
/// [`#[hook]`](macro@crate::hook) with a path to
/// install a hook automatically on every initialization.
///
/// # Errors
///
/// - `HookFailure::ProcNotFound` if no proc exists at `path`, or if called
///   after shutdown.
/// - `HookFailure::AlreadyHooked` if this library already has a hook of either
///   kind on that proc.
///
/// # Panics
///
/// Panics if called off BYOND's thread or before this library's first
/// initialization.
pub fn hook<S: Into<String>>(path: S, hook: ProcHook) -> Result<(), HookFailure> {
	byond_thread::assert_on_it("hooks::hook");
	match super::proc::get_proc(path) {
		Some(p) => hook_by_id(p.id(), Hook::Managed(hook, p.path().into())),
		None => Err(HookFailure::ProcNotFound)
	}
}

/// Removes this library's hook from the first definition (override ID 0) of
/// the proc at `path`, returning `true` if it had one.
///
/// Accepts proc paths in the same format as [`Proc::find`] and removes a hook
/// of either kind, like [`Proc::unhook`]. Returns `false` if no proc exists at
/// `path`.
///
/// # Panics
///
/// Panics if called off BYOND's thread or before this library's first
/// initialization.
pub fn unhook<S: Into<String>>(path: S) -> bool {
	byond_thread::assert_on_it("hooks::unhook");
	super::proc::get_proc(path).is_some_and(|p| unhook_by_id(p.id()))
}

impl Proc {
	/// Installs `hook` on this specific proc definition (by proc ID), allowing
	/// individual overrides to be hooked independently.
	///
	/// The hook remains active until [`Proc::unhook`], [`unhook`], or shutdown
	/// removes it. Does not check that this proc ID exists in the current
	/// world.
	///
	/// # Errors
	///
	/// Returns `HookFailure::AlreadyHooked` if this library already has a hook
	/// of either kind on this proc ID.
	///
	/// # Panics
	///
	/// Panics if called off BYOND's thread or before this library's first
	/// initialization.
	pub fn hook(&self, hook: ProcHook) -> Result<(), HookFailure> {
		byond_thread::assert_on_it("Proc::hook");
		hook_by_id(self.id(), Hook::Managed(hook, self.path().into()))
	}

	/// Installs a raw hook on this specific proc definition (by proc ID).
	///
	/// Every call to this proc that reaches the `call_proc_by_id` detour then
	/// runs `hook` with BYOND's raw values in place of the proc's DM code,
	/// unless the hook declines the call. On Linux `516.1687`, an interpreted
	/// `..()` into a parent proc does not pass through the detour, so a raw
	/// hook on the parent does not run for that call.
	///
	/// The hook remains active until [`Proc::unhook`], [`unhook`], or
	/// [`clear_hooks`] (which shutdown and a failed initialization call)
	/// removes it, and must be installed again for each new world. Does not
	/// check that this proc ID exists in the current world.
	///
	/// # Errors
	///
	/// - `HookFailure::CallsBypassDetour` on Linux BYOND builds before
	///   `516.1664`, where calls do not reach the `call_proc_by_id` detour.
	/// - `HookFailure::AlreadyHooked` if this library already has a hook of
	///   either kind on this proc ID.
	///
	/// # Panics
	///
	/// Panics if called off BYOND's thread or before this library's first
	/// initialization.
	///
	/// # Safety
	///
	/// `hook` must keep the [`RawProcHook`] contract: when it returns `1`,
	/// write a value that owns one reference into `out` and release each
	/// argument once, and otherwise leave both alone.
	pub unsafe fn hook_raw(&self, hook: RawProcHook) -> Result<(), HookFailure> {
		byond_thread::assert_on_it("Proc::hook_raw");
		if calls_bypass_detour() {
			return Err(HookFailure::CallsBypassDetour);
		}
		hook_by_id(self.id(), Hook::Raw(hook))
	}

	/// Removes this library's hook from this proc ID, returning `true` if it
	/// had one.
	///
	/// Removes a hook of either kind, including one registered with
	/// `#[hook("...")]`, which is installed again at the next initialization. A
	/// hook may remove itself while it runs: the call already running finishes
	/// with that hook, and later calls run the proc's DM code.
	///
	/// # Panics
	///
	/// Panics if called off BYOND's thread or before this library's first
	/// initialization.
	pub fn unhook(&self) -> bool {
		byond_thread::assert_on_it("Proc::unhook");
		unhook_by_id(self.id())
	}

	/// Returns `true` if this library currently has a hook of either kind
	/// installed on this proc ID.
	///
	/// Does not report hooks installed by other auxtools libraries loaded into
	/// the same world.
	///
	/// # Panics
	///
	/// Panics if called off BYOND's thread or before this library's first
	/// initialization.
	pub fn is_hooked(&self) -> bool {
		byond_thread::assert_on_it("Proc::is_hooked");
		PROC_HOOKS.0.borrow().get(self.id().0 as usize).is_some_and(Option::is_some)
	}
}

#[no_mangle]
extern "C" fn on_runtime(error: *const c_char) {
	let str = crate::string::text_of(unsafe { CStr::from_ptr(error) }.to_bytes());

	for func in inventory::iter::<RuntimeErrorHook> {
		let _ = crate::catch_panic(|| func.0(&str));
	}
}

fn call_hook(hook: ProcHook, src: &Value, usr: &Value, args: Vec<Value>) -> DMResult {
	crate::catch_panic(|| hook(src, usr, args)).unwrap_or_else(|panic| Err(crate::runtime!("panicked: {}", crate::panic_message(&*panic))))
}

fn hook_failed(path: &str, error: &crate::Error) {
	if let (Some(trace), Ok(message)) = (
		Proc::find("/proc/auxtools_stack_trace"),
		Value::from_string(format!("{} HookPath: {}", error.message(), path))
	) {
		let _ = trace.call(&[&message]);
	}
}

pub(crate) fn calls_bypass_detour() -> bool {
	cfg!(unix) && crate::version::get().1 < 1664
}

static RETURN_DOT: [u32; 1] = [0x00];

pub(crate) unsafe fn proc_starting(ctx: *mut raw_types::procs::ExecutionContext) {
	if std::ptr::eq(*(*ctx).bytecode() as *const u32, RETURN_DOT.as_ptr()) {
		return;
	}
	let instance = *(*ctx).proc_instance();
	if crate::on_proc_call((*instance).proc, (*instance).src.tag) && *(*ctx).bytecode_offset() == 0 {
		if let Some(proc) = Proc::from_id((*instance).proc) {
			let (now, _) = proc.bytecode_mut_ptr();
			*(*ctx).bytecode_mut() = now;
		}
	}

	let proc_id = (*instance).proc;
	if HOOKED_LOW_WORDS[proc_id.0 as usize & 0xFFFF] == 0 {
		return;
	}
	let (hook, path) = match hook_at(proc_id) {
		None | Some(Hook::Raw(_)) => return,
		Some(Hook::Managed(hook, path)) => (hook, path)
	};
	let src = Value::from_raw_borrowed((*instance).src);
	let usr = Value::from_raw_borrowed((*instance).usr);
	let args = std::slice::from_raw_parts((*instance).args(), (*instance).args_count() as usize)
		.iter()
		.map(|v| Value::from_raw_borrowed(*v))
		.collect();
	let result = match call_hook(hook, &src, &usr, args) {
		Ok(r) => {
			let raw = r.raw;
			std::mem::forget(r);
			raw
		}
		Err(e) => {
			hook_failed(&path, &e);
			Value::NULL.raw
		}
	};
	*(*ctx).dot_mut() = result;
	*(*ctx).bytecode_mut() = RETURN_DOT.as_ptr() as *mut u32;
	*(*ctx).bytecode_offset_mut() = 0;
}

#[no_mangle]
extern "C" fn call_proc_by_id_hook(
	ret: *mut raw_types::values::Value,
	usr_raw: raw_types::values::Value,
	proc_type: u32,
	proc_id: raw_types::procs::ProcId,
	override_depth: u32,
	src_raw: raw_types::values::Value,
	args_ptr: *mut raw_types::values::Value,
	num_args: usize,
	_callback: u32,
	_callback_value: u32
) -> u8 {
	crate::on_proc_call(proc_id, src_raw.tag);

	let (hook, path) = match hook_at(proc_id) {
		None => return 0,
		Some(Hook::Raw(hook)) => {
			let answer = unsafe { hook(ret, src_raw, usr_raw, args_ptr, num_args as u32, proc_type, override_depth, proc_id) };
			return u8::from(answer == 1);
		}
		Some(Hook::Managed(hook, path)) => (hook, path)
	};

	let (src, usr, args) = unsafe {
		(
			Value::from_raw_borrowed(src_raw),
			Value::from_raw_borrowed(usr_raw),
			std::slice::from_raw_parts(args_ptr, num_args)
				.iter()
				.map(|v| Value::from_raw_owned(*v))
				.collect()
		)
	};

	let result = match call_hook(hook, &src, &usr, args) {
		Ok(r) => {
			let result_raw = r.raw;
			std::mem::forget(r);
			result_raw
		}
		Err(e) => {
			hook_failed(&path, &e);
			Value::NULL.raw
		}
	};
	unsafe {
		*ret = result;
	}
	1
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn proc_ids_sharing_low_bits_share_a_count() {
		let (first, second) = (raw_types::procs::ProcId(1), raw_types::procs::ProcId(0x10001));
		mark_low_word(first);
		mark_low_word(second);
		unmark_low_word(first);
		assert_ne!(unsafe { HOOKED_LOW_WORDS[1] }, 0);
		unmark_low_word(second);
		assert_eq!(unsafe { HOOKED_LOW_WORDS[1] }, 0);
	}
}
