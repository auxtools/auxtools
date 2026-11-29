use std::{
	cell::RefCell,
	collections::{hash_map::Entry, HashMap},
	fmt,
	marker::PhantomData
};

use ahash::RandomState;
use fxhash::FxHashMap;

use crate::*;

/// A handle to a single DM proc definition.
///
/// Obtain a `Proc` from [`Proc::find`], `Proc::find_override`,
/// `Proc::overrides`, or [`Proc::from_id`], and read its BYOND proc ID and
/// normalized path (with `/proc/` and `/verb/` removed) with `Proc::id` and
/// `Proc::path`. Every constructor validates against BYOND's proc table, so a
/// `Proc` names an existing proc when created. Proc IDs are valid only within
/// the world they came from. Lookup tables are thread-local and cleared on
/// shutdown, so a `Proc` kept across a reboot refers to whatever proc holds
/// that ID in the new world.
///
/// Neither `Send` nor `Sync`, because calling a proc from another thread would
/// execute DM code concurrently with BYOND's tick.
///
/// ```compile_fail
/// fn assert_send<T: Send>() {}
/// assert_send::<auxtools::Proc>();
/// ```
///
/// # Examples
///
/// ```no_run
/// use auxtools::*;
///
/// #[hook("/proc/call_twice")]
/// fn call_twice(x: Value) {
/// 	let double = Proc::find("/proc/double").ok_or_else(|| runtime!("no /proc/double"))?;
/// 	let once = double.call(&[&x])?;
/// 	double.call(&[&once])
/// }
/// ```
#[derive(Clone)]
pub struct Proc {
	id: raw_types::procs::ProcId,
	path: String,
	not_send: PhantomData<*mut ()>
}

fn entry_by_id(id: raw_types::procs::ProcId) -> *mut raw_types::procs::ProcEntry {
	let mut entry: *mut raw_types::procs::ProcEntry = std::ptr::null_mut();
	unsafe {
		assert_eq!(raw_types::funcs::get_proc_array_entry(&mut entry, id), 1);
	}
	entry
}

impl Proc {
	#[doc(hidden)]
	/// Override ID (`u32::MAX`) assigned to a proc set apart with
	/// [`Proc::set_apart`].
	pub const APART: u32 = u32::MAX;

	/// Returns this proc's ID in BYOND's proc table.
	///
	/// Each override has its own ID. The returned ID is valid only within the
	/// world it came from.
	pub const fn id(&self) -> raw_types::procs::ProcId {
		self.id
	}

	/// Returns this proc's normalized DM path.
	///
	/// The path has `/proc/` and `/verb/` segments removed, so `/mob/proc/foo`
	/// becomes `/mob/foo` and `/proc/foo` becomes `/foo`.
	pub fn path(&self) -> &str {
		&self.path
	}

	/// Returns every definition of the proc at `path` in override ID order.
	///
	/// Accepts proc paths in the same format as `Proc::find`. Override ID `0`
	/// comes first, following BYOND's proc table order. Returns an empty `Vec`
	/// if no matching proc exists, or if called before initialization, after
	/// shutdown, or off BYOND's thread.
	pub fn overrides<S: Into<String>>(path: S) -> Vec<Self> {
		let path = strip_path(path.into());
		PROCS_BY_NAME.with(|h| h.borrow().get(&path).cloned().unwrap_or_default())
	}

	#[doc(hidden)]
	/// Replaces the library's list of proc definitions for `path`, assigning
	/// each entry an override ID equal to its position in `procs`.
	///
	/// Updates only the library's thread-local lookup table (cleared at
	/// shutdown), not BYOND's internal tables. Definitions omitted from `procs`
	/// are no longer returned by [`Proc::find_override`], although their
	/// `override_id` method continues to report their previous ID.
	pub fn set_overrides<S: Into<String>>(path: S, procs: Vec<Self>) {
		let path = strip_path(path.into());
		PROC_OVERRIDE_IDS.with(|override_ids| {
			let mut override_ids = override_ids.borrow_mut();
			for (i, proc) in procs.iter().enumerate() {
				override_ids.insert(proc.id, i as u32);
			}
		});
		PROCS_BY_NAME.with(|h| h.borrow_mut().insert(path, procs));
	}

	#[doc(hidden)]
	/// Returns a pointer to this proc's entry in BYOND's proc table, or null if
	/// the ID does not exist.
	///
	/// The pointer is valid only until DM code runs again or the proc table
	/// grows, because BYOND may reallocate the table in memory.
	pub fn entry(&self) -> *mut raw_types::procs::ProcEntry {
		entry_by_id(self.id)
	}

	/// Finds the first definition (override ID 0) of the proc at `path`.
	///
	/// `path` may be written with or without `/proc/` and `/verb/`. Use
	/// [`Proc::find_override`] to look up subsequent definitions. Returns
	/// `None` if no matching proc exists, or if called before initialization,
	/// after shutdown, or off BYOND's thread.
	pub fn find<S: Into<String>>(path: S) -> Option<Self> {
		get_proc(path)
	}

	/// Finds the definition of `path` with the given `override_id`.
	///
	/// Accepts proc paths in the same format as [`Proc::find`]. Override ID `0`
	/// is the first definition at `path`, `1` is the next, and so on in BYOND's
	/// proc table order. Returns `None` if no such definition exists, or if
	/// called before initialization, after shutdown, or off BYOND's thread.
	pub fn find_override<S: Into<String>>(path: S, override_id: u32) -> Option<Self> {
		get_proc_override(path, override_id)
	}

	/// Returns the `Proc` for proc ID `id`, reading its path from BYOND's proc
	/// table.
	///
	/// Bypasses the library's proc lookup table and returns `None` if `id` is
	/// past the end of BYOND's proc table. Call on BYOND's thread while the
	/// library is initialized.
	///
	/// # Panics
	///
	/// Panics if BYOND raises an error while reading the proc table.
	pub fn from_id(id: raw_types::procs::ProcId) -> Option<Self> {
		let proc_entry = entry_by_id(id);
		if proc_entry.is_null() {
			return None;
		}
		let path = strip_path(unsafe { StringRef::from_id((*proc_entry).path).into() });
		Some(Proc {
			id,
			path,
			not_send: PhantomData
		})
	}

	/// Returns the source file named by this proc's first instruction, if any.
	///
	/// The returned `StringRef` holds its own BYOND reference. Returns `None`
	/// if the bytecode does not start with a file record or if that record
	/// names no file.
	///
	/// # Safety
	///
	/// Reads the proc's bytecode via [`Proc::bytecode`] and requires the same
	/// safety invariants.
	pub unsafe fn file_name(&self) -> Option<StringRef> {
		let bytecode = self.bytecode();
		if bytecode.len() < 2 || bytecode[0] != 0x84 {
			return None;
		}

		let file_id = raw_types::strings::StringId(bytecode[0x01]);
		if !file_id.is_valid() {
			return None;
		}

		Some(StringRef::from_id(file_id))
	}

	/// Returns this proc's parameter names in declaration order.
	///
	/// Must be called on BYOND's thread (not checked). Each returned
	/// `StringRef` holds a BYOND reference. Returns an empty `Vec` if this
	/// proc's ID has no entry in BYOND's proc table or if the proc has no
	/// parameter table (for example, a type's initializer proc).
	pub fn parameter_names(&self) -> Vec<StringRef> {
		use raw_types::misc::AsMiscId;
		let entry = self.entry();
		if entry.is_null() {
			return vec![];
		}
		unsafe {
			let parameters = (*entry).metadata.parameters;
			if parameters.as_misc_id().raw() == runtime_tables::NONE {
				return vec![];
			}
			let (data, count) = raw_types::misc::get_parameters(parameters);
			(0..count).map(|i| StringRef::from_variable_id((*data.add(i)).name)).collect()
		}
	}

	/// Returns the names of this proc's local variables in frame slot order.
	///
	/// Parameters are excluded, and each returned `StringRef` holds a BYOND
	/// reference. Must be called on BYOND's thread (not checked). Returns an
	/// empty `Vec` if this proc's ID has no entry in BYOND's proc table.
	pub fn local_names(&self) -> Vec<StringRef> {
		let entry = self.entry();
		if entry.is_null() {
			return vec![];
		}
		unsafe {
			let (names, count) = raw_types::misc::get_locals((*entry).metadata.locals);
			(0..count).map(|i| StringRef::from_variable_id(*names.add(i))).collect()
		}
	}

	/// Replaces this proc's bytecode for subsequent calls.
	///
	/// Allocates a new bytecode entry for the proc unless it already has an
	/// unshared entry created by this library. Active frames continue running
	/// the previous bytecode. The library keeps the replacement buffer alive
	/// until shutdown, when unshared entries are restored to their original
	/// bytecode.
	///
	/// The first call in each world scans BYOND's code for additional
	/// functions, which is slow in an unoptimized build (see the crate root
	/// documentation).
	///
	/// # Safety
	///
	/// auxtools does not validate `bytecode`, so bytecode that is invalid for
	/// the running BYOND build can crash or corrupt the world. The caller must
	/// ensure:
	///
	/// - `bytecode` is valid DM bytecode for the running BYOND build (opcodes
	///   and operand layouts differ between builds).
	/// - Every jump lands on an instruction boundary inside `bytecode`.
	/// - Every string, proc, type, and variable ID named in `bytecode` exists
	///   in the running world.
	/// - `bytecode` uses no more local-variable slots than the proc's locals
	///   table declares (`Proc::locals_count`), because frames are sized from
	///   that table and replacing the bytecode does not change it.
	/// - This method is called on BYOND's thread while the library is
	///   initialized.
	///
	/// # Errors
	///
	/// Returns an error without modifying the proc if `bytecode` exceeds 65,535
	/// words or if BYOND cannot allocate a new bytecode entry (including when
	/// auxtools cannot find the BYOND functions it needs on this build).
	///
	/// # Panics
	///
	/// Panics if called before the library is initialized or after shutdown.
	pub unsafe fn set_bytecode(&self, bytecode: Vec<u32>) -> Result<(), String> {
		crate::bytecode_manager::set_bytecode(self, bytecode)
	}

	#[doc(hidden)]
	/// Registers all procs from ID `first` to the end of BYOND's proc table in
	/// the library's lookup table (`find`, `overrides`).
	///
	/// Intended for procs added after initialization with
	/// `runtime_tables::add_proc`. Each proc is appended to its path's override
	/// list, so registering the same ID more than once duplicates the entry and
	/// shifts subsequent override IDs.
	pub fn add_to_table(first: raw_types::procs::ProcId) {
		let mut id = first.0;
		while let Some(proc) = Proc::from_id(raw_types::procs::ProcId(id)) {
			register_proc(proc);
			id += 1;
		}
	}

	/// Returns the number of local variables declared in this proc.
	///
	/// Parameters are excluded, matching the length of `Proc::local_names`.
	/// Must be called on BYOND's thread (not checked). Returns `0` if this
	/// proc's ID has no entry in BYOND's proc table.
	pub fn locals_count(&self) -> usize {
		let entry = self.entry();
		if entry.is_null() {
			return 0;
		}
		unsafe { raw_types::misc::get_locals((*entry).metadata.locals).1 }
	}

	#[doc(hidden)]
	/// Returns a mutable pointer to this proc's current bytecode buffer and its
	/// length in 32-bit words.
	///
	/// # Safety
	///
	/// Must be called on BYOND's thread for a proc ID valid in the current
	/// world. Other procs may share the same bytecode buffer, so writing
	/// through the pointer affects them unless `own_code` is called first. The
	/// pointer remains valid only until the proc's bytecode is replaced or the
	/// world shuts down.
	pub unsafe fn bytecode_mut_ptr(&self) -> (*mut u32, u16) {
		raw_types::misc::get_bytecode((*self.entry()).metadata.bytecode)
	}

	/// Returns this proc's current bytecode as a slice of at most 65,535 words.
	///
	/// Multiple procs may share the same underlying bytecode buffer.
	///
	/// # Safety
	///
	/// Must be called on BYOND's thread while the library is initialized, for a
	/// proc ID valid in the current world. The returned slice's lifetime is not
	/// tied to the underlying buffer, so it must not be held across
	/// [`Proc::set_bytecode`], any DM execution, or shutdown.
	pub unsafe fn bytecode(&self) -> &[u32] {
		let (ptr, count) = self.bytecode_mut_ptr();
		std::slice::from_raw_parts(ptr, count as usize)
	}

	/// Synchronously calls this proc on BYOND's thread with `null` for `src`
	/// and `usr`.
	///
	/// Takes a temporary reference to each argument so the caller's `Value`s
	/// remain valid, and returns a `Value` owning the reference returned by
	/// BYOND. If this library has hooked the proc, the hook executes in place
	/// of the DM code.
	///
	/// Runtime errors inside the proc follow BYOND's normal error handling
	/// while this method still returns `Ok`. Because this runs DM code, any
	/// slice obtained from `Proc::bytecode` before the call must not be used
	/// afterward.
	///
	/// # Errors
	///
	/// Returns an error (`proc call failed`) only if the call into BYOND itself
	/// fails.
	pub fn call(&self, args: &[&Value]) -> runtime::DMResult {
		let mut ret = raw_types::values::Value {
			tag: raw_types::values::ValueTag::Null,
			data: raw_types::values::ValueData { id: 0 }
		};

		unsafe {
			for v in args {
				raw_types::funcs::inc_ref_count(v.raw);
			}

			let args: Vec<_> = args.iter().map(|e| e.raw).collect();

			if raw_types::funcs::call_proc_by_id(&mut ret, Value::NULL.raw, 2, self.id, 0, Value::NULL.raw, args.as_ptr(), args.len(), 0, 0) == 1 {
				return Ok(Value::from_raw_owned(ret));
			}
		}

		Err(runtime!("proc call failed"))
	}

	#[doc(hidden)]
	/// Moves this proc out of its path's override list and assigns it the
	/// override ID [`Proc::APART`].
	///
	/// Updates only the library's lookup table without modifying BYOND's
	/// tables. The proc keeps its BYOND proc ID, subsequent overrides shift
	/// down by one override ID, and [`Proc::find`], [`Proc::find_override`]
	/// (for numeric IDs), and `Proc::overrides` no longer return it. Only the
	/// most recently set-apart proc for a given path can be retrieved with
	/// [`Proc::APART`].
	pub fn set_apart(&self) {
		PROC_OVERRIDE_IDS.with(|override_ids| {
			let mut override_ids = override_ids.borrow_mut();
			PROCS_BY_NAME.with(|h| {
				if let Some(procs) = h.borrow_mut().get_mut(&self.path) {
					procs.retain(|proc| proc.id != self.id);
					for (i, proc) in procs.iter().enumerate() {
						override_ids.insert(proc.id, i as u32);
					}
				}
			});
			override_ids.insert(self.id, Self::APART);
		});
		PROCS_APART.with(|apart| apart.borrow_mut().insert(self.path.clone(), self.clone()));
	}

	/// Returns this definition's override ID among the definitions of its path.
	///
	/// Override ID `0` is the first definition (see `Proc::find_override`).
	/// Returns `0` if the library has no record of this proc ID, including
	/// before initialization, after shutdown, or off BYOND's thread.
	pub fn override_id(&self) -> u32 {
		PROC_OVERRIDE_IDS.with(|override_ids| match override_ids.borrow().get(&self.id) {
			Some(id) => *id,
			None => 0
		})
	}
}

impl fmt::Debug for Proc {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let entry = self.entry();
		if entry.is_null() {
			return write!(f, "Proc(no entry for ID {})", self.id.0);
		}
		let path = unsafe { (*entry).path };
		write!(f, "Proc({:?})", unsafe { StringRef::from_id(path) })
	}
}

thread_local!(static PROCS_BY_NAME: RefCell<HashMap<String, Vec<Proc>, RandomState>> = RefCell::new(HashMap::with_hasher(RandomState::default())));
thread_local!(static PROC_OVERRIDE_IDS: RefCell<FxHashMap<raw_types::procs::ProcId, u32>> = RefCell::new(FxHashMap::default()));
thread_local!(static PROCS_APART: RefCell<HashMap<String, Proc, RandomState>> = RefCell::new(HashMap::with_hasher(RandomState::default())));

fn strip_path(p: String) -> String {
	p.replace("/proc/", "/").replace("/verb/", "/")
}

pub fn populate_procs() {
	let mut i: u32 = 0;
	loop {
		let proc = Proc::from_id(raw_types::procs::ProcId(i));
		if proc.is_none() {
			break;
		}
		register_proc(proc.unwrap());

		i += 1;
	}
}

fn register_proc(proc: Proc) {
	PROC_OVERRIDE_IDS.with(|override_ids| {
		let mut override_ids = override_ids.borrow_mut();

		PROCS_BY_NAME.with(|h| {
			match h.borrow_mut().entry(proc.path.clone()) {
				Entry::Occupied(mut o) => {
					let vec = o.get_mut();
					override_ids.insert(proc.id, vec.len() as u32);
					vec.push(proc);
				}
				Entry::Vacant(v) => {
					override_ids.insert(proc.id, 0);
					v.insert(vec![proc]);
				}
			};
		});
	});
}

pub fn clear_procs() {
	PROCS_BY_NAME.with(|h| h.borrow_mut().clear());
	PROC_OVERRIDE_IDS.with(|override_ids| override_ids.borrow_mut().clear());
	PROCS_APART.with(|apart| apart.borrow_mut().clear());
}

pub fn get_proc_override<S: Into<String>>(path: S, override_id: u32) -> Option<Proc> {
	let s = strip_path(path.into());
	if override_id == Proc::APART {
		return PROCS_APART.with(|apart| apart.borrow().get(&s).cloned());
	}
	let found = PROCS_BY_NAME.with(|h| h.borrow().get(&s)?.get(override_id as usize).cloned());
	if found.is_none() && s.ends_with("/(init)") && adopt_named(&s) {
		return PROCS_BY_NAME.with(|h| h.borrow().get(&s)?.get(override_id as usize).cloned());
	}
	found
}

fn adopt_named(path: &str) -> bool {
	if PROCS_BY_NAME.with(|h| h.borrow().contains_key(path)) {
		return false;
	}
	let unnamed = PROCS_BY_NAME.with(|h| h.borrow().get("").cloned().unwrap_or_default());
	let named: Vec<Proc> = unnamed
		.iter()
		.filter_map(|proc| Proc::from_id(proc.id))
		.filter(|proc| proc.path == path)
		.collect();
	let any = !named.is_empty();
	for proc in named {
		register_proc(proc);
	}
	any
}

pub fn get_proc<S: Into<String>>(path: S) -> Option<Proc> {
	get_proc_override(path, 0)
}
