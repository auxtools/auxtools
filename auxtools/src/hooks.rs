//! Runtime installation and removal of DM proc hooks.
//!
//! Use [`hook`] to hook a proc by path and `clear_hooks` to remove all hooks
//! installed by this library. To hook a specific definition by proc ID, use
//! `Proc::hook`. Most libraries use the [`#[hook]`](macro@crate::hook)
//! attribute macro instead, which installs its hook automatically at every
//! initialization.
//!
//! `HookFailure` and `ProcHook` are also re-exported at the crate root.

use std::{
	cell::RefCell,
	collections::HashMap,
	ffi::{c_void, CStr},
	hash::{BuildHasherDefault, DefaultHasher},
	os::raw::c_char
};

use retour::RawDetour;

use super::{proc::Proc, raw_types, value::Value};
use crate::{byond_thread, runtime::DMResult};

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
/// format each variant as a human-readable message (`"proc not found"` or
/// `"proc is already hooked"`) used in initialization errors.
pub enum HookFailure {
	/// No proc exists at the given path.
	///
	/// Also returned by `hooks::hook` when the library is not initialized for
	/// the current world, because the proc lookup table is empty after
	/// shutdown. Formats as `proc not found` with `Debug`.
	ProcNotFound,
	/// This library already has a hook installed on that proc ID.
	///
	/// Applies to hooks installed via `hooks::hook`, `Proc::hook`, or
	/// `#[hook("...")]`. Hooks installed by other auxtools libraries in the
	/// same world are not detected. Formats as `proc is already hooked` with
	/// `Debug`.
	AlreadyHooked
}

impl std::fmt::Debug for HookFailure {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			Self::ProcNotFound => write!(f, "proc not found"),
			Self::AlreadyHooked => write!(f, "proc is already hooked")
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

struct GameThreadOnly<T>(T);

unsafe impl<T> Sync for GameThreadOnly<T> {}

static PROC_HOOKS: GameThreadOnly<RefCell<HashMap<raw_types::procs::ProcId, (ProcHook, String), BuildHasherDefault<DefaultHasher>>>> =
	GameThreadOnly(RefCell::new(HashMap::with_hasher(BuildHasherDefault::new())));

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

fn hook_by_id(id: raw_types::procs::ProcId, hook: ProcHook, hook_path: String) -> Result<(), HookFailure> {
	let mut map = PROC_HOOKS.0.borrow_mut();
	if let std::collections::hash_map::Entry::Vacant(e) = map.entry(id) {
		e.insert((hook, hook_path));
		unsafe {
			let count = &mut HOOKED_LOW_WORDS[id.0 as usize & 0xFFFF];
			*count = count.saturating_add(1);
		}
		Ok(())
	} else {
		Err(HookFailure::AlreadyHooked)
	}
}

/// Removes all proc hooks installed by this library, including those
/// registered with `#[hook("...")]`.
///
/// Called automatically during shutdown and on a failed initialization. Hooks
/// registered with `#[hook("...")]` are installed again at the next
/// initialization. The hook table is unsynchronized, so this function may
/// only be called on BYOND's thread.
///
/// # Panics
///
/// Panics if called off BYOND's thread or before this library's first
/// initialization.
pub fn clear_hooks() {
	byond_thread::assert_on_it("clear_hooks");
	PROC_HOOKS.0.borrow_mut().clear();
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
/// The hook remains active until shutdown removes it and must be re-installed
/// for each new world. Use [`#[hook]`](macro@crate::hook) with a path to
/// install a hook automatically on every initialization.
///
/// # Errors
///
/// - `HookFailure::ProcNotFound` if no proc exists at `path`, or if called
///   after shutdown.
/// - `HookFailure::AlreadyHooked` if this library already has a hook on that
///   proc.
///
/// # Panics
///
/// Panics if called off BYOND's thread or before this library's first
/// initialization.
pub fn hook<S: Into<String>>(path: S, hook: ProcHook) -> Result<(), HookFailure> {
	byond_thread::assert_on_it("hooks::hook");
	match super::proc::get_proc(path) {
		Some(p) => hook_by_id(p.id(), hook, p.path().to_owned()),
		None => Err(HookFailure::ProcNotFound)
	}
}

impl Proc {
	/// Installs `hook` on this specific proc definition (by proc ID), allowing
	/// individual overrides to be hooked independently.
	///
	/// The hook remains active until shutdown removes it. Does not check that
	/// this proc ID exists in the current world.
	///
	/// # Errors
	///
	/// Returns `HookFailure::AlreadyHooked` if this library already has a hook
	/// on this proc ID.
	///
	/// # Panics
	///
	/// Panics if called off BYOND's thread or before this library's first
	/// initialization.
	pub fn hook(&self, hook: ProcHook) -> Result<(), HookFailure> {
		byond_thread::assert_on_it("Proc::hook");
		hook_by_id(self.id(), hook, self.path().to_owned())
	}

	/// Returns `true` if this library currently has a hook installed on this
	/// proc ID.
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
		PROC_HOOKS.0.borrow().contains_key(&self.id())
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

fn hook_failed(proc_id: raw_types::procs::ProcId, error: &crate::Runtime) {
	let path = PROC_HOOKS.0.borrow().get(&proc_id).map(|(_, path)| path.clone()).unwrap_or_default();
	if let (Some(trace), Ok(message)) = (
		Proc::find("/proc/auxtools_stack_trace"),
		Value::from_string(format!("{} HookPath: {}", error.message, path))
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
	let Some(hook) = PROC_HOOKS.0.borrow().get(&proc_id).map(|(hook, _)| *hook) else {
		return;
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
			hook_failed(proc_id, &e);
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
	_proc_type: u32,
	proc_id: raw_types::procs::ProcId,
	_override_depth: u32,
	src_raw: raw_types::values::Value,
	args_ptr: *mut raw_types::values::Value,
	num_args: usize,
	_callback: u32,
	_callback_value: u32
) -> u8 {
	crate::on_proc_call(proc_id, src_raw.tag);

	let Some(hook) = PROC_HOOKS.0.borrow().get(&proc_id).map(|(hook, _)| *hook) else {
		return 0;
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
			hook_failed(proc_id, &e);
			Value::NULL.raw
		}
	};
	unsafe {
		*ret = result;
	}
	1
}
