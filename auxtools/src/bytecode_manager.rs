use std::{
	cell::RefCell,
	collections::{HashMap, HashSet},
	convert::TryFrom,
	ffi::c_void,
	sync::atomic::{AtomicU32, AtomicU64, Ordering}
};

use crate::{
	debug,
	raw_types::{
		self,
		misc::{MiscId, Misc_V2},
		procs::ProcId
	},
	runtime_tables::{self, ProcEntryWords},
	*
};

static BYTECODE_ALLOCATIONS: ByondStatic<RefCell<Option<State>>> = ByondStatic::new(RefCell::new(None));

static CHANGES: AtomicU64 = AtomicU64::new(0);

static SERIAL: AtomicU32 = AtomicU32::new(u32::MAX);

/// Returns a monotonically increasing counter that advances whenever proc
/// bytecode changes.
///
/// Safe to read from any thread, making it suitable for invalidating bytecode
/// caches. Increments when `Proc::set_bytecode`, `own_code`, or `copy_code`
/// updates a proc's code, when `remember_bytecode` is called, and on every
/// initialization and shutdown.
pub fn bytecode_changes() -> u64 {
	CHANGES.load(Ordering::Relaxed)
}

fn changed() {
	CHANGES.fetch_add(1, Ordering::Relaxed);
}

struct State {
	allocations: HashMap<(ProcId, Vec<u32>), Box<[u32]>>,
	original: HashMap<u32, (*mut u32, u16)>,
	made: HashMap<u32, ProcId>,
	retired_by_address: HashMap<usize, Vec<u32>>
}

pub(crate) fn init(byond: Byond) -> Result<(), String> {
	changed();
	let mut state = BYTECODE_ALLOCATIONS
		.get(byond)
		.try_borrow_mut()
		.map_err(|_| "the bytecode records are busy".to_owned())?;
	*state = Some(State {
		allocations: HashMap::new(),
		original: HashMap::new(),
		made: HashMap::new(),
		retired_by_address: HashMap::new()
	});
	Ok(())
}

fn with_state<R>(byond: Byond, work: impl FnOnce(&mut State) -> Result<R, String>) -> Result<R, String> {
	let mut state = BYTECODE_ALLOCATIONS
		.get(byond)
		.try_borrow_mut()
		.map_err(|_| "the bytecode records are busy".to_owned())?;
	let state = state.as_mut().ok_or_else(|| "no world is initialized".to_owned())?;
	work(state)
}

fn get_active_bytecode_ptrs(byond: Byond) -> HashSet<*mut u32> {
	fn visit(dst: &mut HashSet<*mut u32>, frames: Vec<debug::StackFrame>) {
		for frame in frames {
			let ptr = unsafe { *(*frame.context).bytecode() };

			dst.insert(ptr);
		}
	}

	let stacks = debug::CallStacks::new(byond);

	let mut ptrs = HashSet::new();
	visit(&mut ptrs, stacks.active);
	for stack in stacks.suspended {
		visit(&mut ptrs, stack);
	}

	ptrs
}

pub(crate) fn shutdown(byond: Byond) {
	changed();
	let Some(state) = BYTECODE_ALLOCATIONS.get(byond).try_borrow_mut().ok().and_then(|mut state| state.take()) else {
		return;
	};
	if state.original.is_empty() && state.allocations.is_empty() {
		return;
	}
	let mut kept = get_active_bytecode_ptrs(byond);

	for (entry, original) in state.original {
		unsafe {
			if references(entry) == Ok(1) {
				let _ = point_at(entry, original);
			} else if let Ok((buffer, _)) = code_at(entry) {
				kept.insert(buffer);
			}
		}
	}

	for mut buffer in state.allocations.into_values() {
		if kept.contains(&buffer.as_mut_ptr()) {
			std::mem::forget(buffer);
		}
	}
}

unsafe fn misc_entry(entry: u32) -> Result<*mut Misc_V2, String> {
	let mut misc: *mut c_void = std::ptr::null_mut();
	if raw_types::funcs::get_misc_by_id(&mut misc, MiscId::from_raw(entry)) != 1 || misc.is_null() {
		return Err(format!("misc entry {} does not exist", entry));
	}
	Ok(misc as *mut Misc_V2)
}

unsafe fn code_at(entry: u32) -> Result<(*mut u32, u16), String> {
	let misc = misc_entry(entry)?;
	Ok(((*misc).bytecode.bytecode, (*misc).bytecode.count))
}

unsafe fn point_at(entry: u32, (code, len): (*mut u32, u16)) -> Result<(), String> {
	let misc = misc_entry(entry)?;
	(*misc).bytecode.bytecode = code;
	(*misc).bytecode.count = len;
	Ok(())
}

unsafe fn references(entry: u32) -> Result<u32, String> {
	Ok(*((misc_entry(entry)? as *const u8).add(4) as *const u32))
}

/// Records a copy of `bytecode` under the address `ptr` so [`bytecode_at`] can
/// return the original words after the buffer is modified in place.
///
/// The first record for a given `ptr` is kept until shutdown, and subsequent
/// calls for the same address leave the stored copy unchanged while still
/// advancing [`bytecode_changes`]. `ptr` is used only as a lookup key and is
/// never dereferenced.
///
/// # Errors
///
/// Returns an error if no world is initialized.
pub fn remember_bytecode(byond: Byond, ptr: *const u32, bytecode: &[u32]) -> Result<(), String> {
	changed();
	with_state(byond, |state| {
		state.retired_by_address.entry(ptr as usize).or_insert_with(|| bytecode.to_vec());
		Ok(())
	})
}

/// Returns a copy of the bytecode at `ptr` if this library replaced or recorded
/// it.
///
/// Pass the exact start address of a bytecode buffer. Checks recorded copies
/// from [`remember_bytecode`] or moved procs first, then original buffers
/// replaced by `Proc::set_bytecode`, and finally buffers allocated by
/// `Proc::set_bytecode`. Returns `None` for bytecode this library has not
/// modified or recorded, and when no world is initialized.
pub fn bytecode_at(byond: Byond, ptr: *const u32) -> Option<Vec<u32>> {
	with_state(byond, |state| {
		if let Some(bytecode) = state.retired_by_address.get(&(ptr as usize)) {
			return Ok(Some(bytecode.clone()));
		}

		if let Some(&(original, len)) = state.original.values().find(|(original, _)| std::ptr::eq(*original, ptr)) {
			return Ok(Some(unsafe { crate::raw_types::slice(original, len as usize) }.to_vec()));
		}

		Ok(state
			.allocations
			.values()
			.find(|buffer| buffer.as_ptr() == ptr)
			.map(|buffer| buffer.to_vec()))
	})
	.ok()
	.flatten()
}

fn code_entry(proc: &Proc) -> Result<u32, String> {
	unsafe { runtime_tables::proc_entry(proc.id()) }
		.map(|entry| entry.0[ProcEntryWords::BYTECODE])
		.ok_or_else(|| format!("{} has no proc entry", proc.path()))
}

unsafe fn owned_entry(state: &State, proc: &Proc) -> Option<u32> {
	let entry = code_entry(proc).ok()?;
	(state.made.get(&entry) == Some(&proc.id()) && references(entry) == Ok(1)).then_some(entry)
}

unsafe fn new_entry(code: &[u32]) -> Result<u32, String> {
	let mut words = code.to_vec();
	words.push(0);
	for _ in 0..8 {
		*words.last_mut().unwrap() = SERIAL.fetch_sub(1, Ordering::Relaxed);
		let entry = runtime_tables::intern_misc(&words)?;
		if references(entry)? == 1 && runtime_tables::misc_words(entry).as_ref() == Some(&words) {
			return Ok(entry);
		}
	}
	Err("BYOND returned only shared bytecode entries after eight attempts".to_owned())
}

fn keep_frame_names(byond: Byond, code: *mut u32, proc: ProcId) {
	let stacks = debug::CallStacks::new(byond);
	for frame in stacks.active.iter().chain(stacks.suspended.iter().flatten()) {
		let running = unsafe { *(*frame.context).bytecode() };
		if frame.proc.id() != proc && running == code && !debug::has_local_names(&frame.proc, code) {
			let names = debug::local_names_for(&frame.proc, code);
			debug::set_local_names(&frame.proc, code, names);
		}
	}
}

unsafe fn give_own_entry(state: &mut State, proc: &Proc, keep_address: bool) -> Result<u32, String> {
	let byond = proc.byond();
	let old = code_entry(proc)?;
	let (code, len) = code_at(old)?;
	let words = crate::raw_types::slice(code, len as usize).to_vec();
	let new = new_entry(&words)?;
	let (copy, _) = code_at(new)?;

	if keep_address {
		keep_frame_names(byond, code, proc.id());
		point_at(new, (code, len))?;
		point_at(old, (copy, len))?;
		if let Some(original) = state.original.remove(&old) {
			state.original.insert(new, original);
		}
		debug::copy_local_names(byond, code, copy, |id| id != proc.id());
		state.retired_by_address.entry(code as usize).or_insert(words);
	} else {
		point_at(new, (copy, len))?;
		debug::copy_local_names(byond, code, copy, |id| id == proc.id());
		state.retired_by_address.entry(code as usize).or_insert(words);
	}
	runtime_tables::set_proc_entry_word(proc.id(), ProcEntryWords::BYTECODE, new);
	state.made.insert(new, proc.id());
	changed();
	Ok(new)
}

/// Ensures `proc` has an unshared bytecode entry while keeping its bytecode at
/// the same address.
///
/// If `proc` already has an unshared entry created by this library, does
/// nothing. Otherwise allocates a new entry that takes ownership of the
/// existing bytecode buffer in place (so active frames see subsequent patches)
/// and leaves a copy in the old entry for any other procs sharing it.
///
/// # Errors
///
/// Returns an error if `proc` has no bytecode entry, if BYOND cannot allocate
/// a new entry (which requires `runtime_tables::available`), or if no world is
/// initialized.
///
/// # Safety
///
/// No other library may have replaced `proc`'s bytecode. Because the new entry
/// takes over the existing buffer, another library freeing that buffer at
/// shutdown would cause use-after-free.
pub unsafe fn own_code(proc: &Proc) -> Result<(), String> {
	with_state(proc.byond(), |state| {
		if owned_entry(state, proc).is_none() {
			give_own_entry(state, proc, true).map_err(|e| format!("could not allocate dedicated bytecode for {}: {}", proc.path(), e))?;
		}
		Ok(())
	})
}

/// Allocates a new, unshared bytecode entry for `proc` containing a copy of its
/// bytecode at a new address.
///
/// Always creates a fresh entry, even if `proc` already owns an unshared one.
/// Subsequent calls execute the new copy while already-running frames continue
/// on the previous buffer.
///
/// # Errors
///
/// Returns an error if `proc` has no bytecode entry, if BYOND cannot allocate
/// a new entry, or if no world is initialized.
pub unsafe fn copy_code(proc: &Proc) -> Result<(), String> {
	with_state(proc.byond(), |state| {
		give_own_entry(state, proc, false)
			.map(|_| ())
			.map_err(|e| format!("could not copy bytecode for {}: {}", proc.path(), e))
	})
}

pub(crate) fn set_bytecode(proc: &Proc, bytecode: Vec<u32>) -> Result<(), String> {
	let len = u16::try_from(bytecode.len()).map_err(|_| {
		format!(
			"bytecode length of {} words exceeds the 65535-word limit for {}",
			bytecode.len(),
			proc.path()
		)
	})?;
	with_state(proc.byond(), |state| unsafe {
		let entry = match owned_entry(state, proc) {
			Some(entry) => entry,
			None => give_own_entry(state, proc, false).map_err(|e| format!("could not allocate dedicated bytecode for {}: {}", proc.path(), e))?
		};
		let current = code_at(entry)?;
		state.original.entry(entry).or_insert(current);

		let ptr = state
			.allocations
			.entry((proc.id(), bytecode))
			.or_insert_with_key(|(_, bytecode)| bytecode.clone().into_boxed_slice())
			.as_mut_ptr();
		point_at(entry, (ptr, len))?;
		changed();
		Ok(())
	})
}
