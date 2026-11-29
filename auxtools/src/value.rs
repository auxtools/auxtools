use super::{raw_types, string};
use crate::{list, runtime, runtime::DMResult};
use std::{ffi::CString, fmt, marker::PhantomData};

/// A reference-counted DM value.
///
/// Holds one BYOND reference from creation until drop, and `Clone` acquires an
/// additional reference. Neither `Send` nor `Sync`. Every drop calls into
/// BYOND, including constants, so creating and dropping even `Value::NULL` off
/// BYOND's thread or before the first initialization is unsound. Stored values
/// are not released automatically at shutdown, and dropping one afterward
/// still calls into BYOND, so do not store a `Value` past the hook that
/// created it. Use `WeakValue` via `Value::downgrade` for longer-lived
/// references.
///
/// `PartialEq` and `Hash` compare raw tag and data bits (identity) rather than
/// DM's `==`. `Display` (including `to_string`) formats `null`, numbers, and
/// strings readably, and formats all other values as numeric
/// `Value(TAG, DATA)`. Use `Value::format` for BYOND's text conversion.
///
/// Methods taking a variable name (such as `get` and `set`) require a
/// `StringRef`, `&StringRef`, or `byond_string!`, not `&str`. Use `Value::raw`
/// to inspect the raw tag and data. `From` conversions are provided for `f32`,
/// `i32`, `u32`, `bool`, `&Value`, `StringRef`, `&StringRef`, `List`, `&List`,
/// and `&Vec<T>`.
///
/// # Examples
///
/// ```no_run
/// use auxtools::*;
///
/// #[hook("/datum/counter/proc/bump")]
/// fn bump(amount: Value) {
/// 	let count = src.get_number(byond_string!("count"))? + amount.as_number()?;
/// 	src.set(byond_string!("count"), count)?;
/// 	src.call("on_bumped", &[&Value::from(count)])?;
/// 	Ok(Value::from(count))
/// }
/// ```
pub struct Value {
	pub(crate) raw: raw_types::values::Value,
	phantom: PhantomData<*mut ()>
}

impl PartialEq for Value {
	fn eq(&self, other: &Self) -> bool {
		unsafe { self.raw.tag == other.raw.tag && self.raw.data.id == other.raw.data.id }
	}
}

impl Eq for Value {}

impl std::hash::Hash for Value {
	fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
		unsafe {
			self.raw.tag.hash(state);
			self.raw.data.id.hash(state);
		}
	}
}

impl Drop for Value {
	fn drop(&mut self) {
		unsafe {
			raw_types::funcs::dec_ref_count(self.raw);
		}
	}
}

impl Value {
	/// Handle to DM's `global` namespace (not the `global.vars` list).
	///
	/// Use [`Value::get`] and [`Value::set`] on `Value::GLOBAL` to read and
	/// write global variables.
	pub const GLOBAL: Self = Self {
		raw: raw_types::values::Value {
			tag: raw_types::values::ValueTag::World,
			data: raw_types::values::ValueData { id: 1 }
		},
		phantom: PhantomData {}
	};
	/// DM's `null` value.
	///
	/// Constructing this constant does not call into BYOND, though dropping a
	/// `Value` still does.
	pub const NULL: Self = Self {
		raw: raw_types::values::Value {
			tag: raw_types::values::ValueTag::Null,
			data: raw_types::values::ValueData { number: 0.0 }
		},
		phantom: PhantomData {}
	};
	/// Handle to DM's `world` object.
	///
	/// Constructing this constant does not call into BYOND. Use [`Value::get`]
	/// to read `world` variables.
	pub const WORLD: Self = Self {
		raw: raw_types::values::Value {
			tag: raw_types::values::ValueTag::World,
			data: raw_types::values::ValueData { id: 0 }
		},
		phantom: PhantomData {}
	};

	/// Creates a `Value` from a raw `tag` and `data`, taking a new BYOND
	/// reference.
	///
	/// # Safety
	///
	/// Must be called on BYOND's thread after the library has been initialized
	/// (before the first initialization, incrementing the reference count goes
	/// through a null function pointer), and `(tag, data)` must identify a
	/// value that currently exists in BYOND.
	pub unsafe fn new(tag: raw_types::values::ValueTag, data: raw_types::values::ValueData) -> Value {
		let raw = raw_types::values::Value { tag, data };
		raw_types::funcs::inc_ref_count(raw);

		Value {
			raw,
			phantom: PhantomData {}
		}
	}

	/// Creates a turf `Value` for `id` without bounds checking or incrementing
	/// its reference count.
	///
	/// Does not call into BYOND when constructing the value, though dropping
	/// the returned `Value` still releases a BYOND reference. Use
	/// [`Value::turf_by_id`] or [`Value::turf`] for bounds-checked
	/// alternatives.
	///
	/// # Safety
	///
	/// `id` must be less than `world.maxx * world.maxy * world.maxz`.
	pub const unsafe fn turf_by_id_unchecked(id: u32) -> Value {
		Value {
			raw: raw_types::values::Value {
				tag: raw_types::values::ValueTag::Turf,
				data: raw_types::values::ValueData { id }
			},
			phantom: PhantomData {}
		}
	}

	/// Returns the turf at 0-based map index `id`.
	///
	/// For 1-based DM coordinates `(x, y, z)`, the index is
	/// `(x - 1) + (y - 1) * world.maxx + (z - 1) * world.maxx * world.maxy`.
	/// Reads `world.maxx`, `world.maxy`, and `world.maxz` on each call and must
	/// be called on BYOND's thread. See [`Value::turf`] to look up by
	/// coordinates.
	///
	/// # Errors
	///
	/// Returns an error if `id` is greater than or equal to
	/// `world.maxx * world.maxy * world.maxz`, or if reading the map dimensions
	/// fails.
	///
	/// # Panics
	///
	/// Panics if called before the first initialization or after shutdown.
	pub fn turf_by_id(id: u32) -> DMResult {
		let world = Self::WORLD;
		let max_x = world.get_number(crate::byond_string!("maxx"))? as u32;
		let max_y = world.get_number(crate::byond_string!("maxy"))? as u32;
		let max_z = world.get_number(crate::byond_string!("maxz"))? as u32;
		if id < max_x * max_y * max_z {
			Ok(unsafe { Value::turf_by_id_unchecked(id) })
		} else {
			Err(runtime!("cannot get turf with invalid ID {}", id))
		}
	}

	/// Returns the turf at 1-based DM coordinates `(x, y, z)`.
	///
	/// Reads `world.maxx`, `world.maxy`, and `world.maxz` on each call and must
	/// be called on BYOND's thread.
	///
	/// # Errors
	///
	/// Returns an error if any coordinate is outside `1..=max` for its axis
	/// (including `0`).
	///
	/// # Panics
	///
	/// Panics if called before the first initialization or after shutdown.
	pub fn turf(x: u32, y: u32, z: u32) -> DMResult {
		let world = Self::WORLD;
		let max_x = world.get_number(crate::byond_string!("maxx"))? as u32;
		let max_y = world.get_number(crate::byond_string!("maxy"))? as u32;
		let max_z = world.get_number(crate::byond_string!("maxz"))? as u32;
		let out_of_range = || runtime!("turf coordinates ({}, {}, {}) are out of range", x, y, z);
		let (Some(x0), Some(y0), Some(z0)) = (x.checked_sub(1), y.checked_sub(1), z.checked_sub(1)) else {
			return Err(out_of_range());
		};
		if x0 < max_x && y0 < max_y && z0 < max_z {
			Ok(unsafe { Value::turf_by_id_unchecked(x0 + y0 * max_x + z0 * max_x * max_y) })
		} else {
			Err(out_of_range())
		}
	}

	fn get_by_id(&self, name_id: raw_types::strings::StringId) -> DMResult {
		let mut val = raw_types::values::Value {
			tag: raw_types::values::ValueTag::Null,
			data: raw_types::values::ValueData { id: 0 }
		};

		unsafe {
			if raw_types::funcs::get_variable(&mut val, self.raw, name_id) != 1 {
				let varname: String = string::StringRef::from_id(name_id).into();
				return Err(runtime!("could not read {}.{}", &self, varname));
			}

			Ok(Self::from_raw_borrowed(val))
		}
	}

	fn set_by_id(&self, name_id: raw_types::strings::StringId, new_value: raw_types::values::Value) -> Result<(), runtime::Runtime> {
		unsafe {
			if raw_types::funcs::set_variable(self.raw, name_id, new_value) != 1 {
				let varname: String = string::StringRef::from_id(name_id).into();
				return Err(runtime!("could not write to {}.{}", self, varname));
			}
		}
		Ok(())
	}

	/// Reads the variable `name` of this value, returning a `Value` with a new
	/// reference.
	///
	/// Must be called on BYOND's thread. `name` accepts a `StringRef`,
	/// `&StringRef`, or `byond_string!(...)` (not `&str`). Works on
	/// `Value::GLOBAL` for global variables and `Value::WORLD` for `world`
	/// variables.
	///
	/// # Errors
	///
	/// Returns an error if BYOND raises a runtime error while reading the
	/// variable (for example, reading a variable on `null`).
	pub fn get<S: Into<string::StringRef>>(&self, name: S) -> DMResult {
		let name = name.into();
		self.get_by_id(name.id())
	}

	/// Reads the variable `name` of this value as a number.
	///
	/// Must be called on BYOND's thread. `name` accepts a `StringRef`,
	/// `&StringRef`, or `byond_string!(...)` (not `&str`).
	///
	/// # Errors
	///
	/// Returns an error if reading the variable fails or if the variable does
	/// not hold a number (no conversion is performed, so a numeric string is an
	/// error).
	pub fn get_number<S: Into<string::StringRef>>(&self, name: S) -> DMResult<f32> {
		self.get(name)?.as_number()
	}

	/// Reads the variable `name` of this value as plain text.
	///
	/// Must be called on BYOND's thread. `name` accepts a `StringRef`,
	/// `&StringRef`, or `byond_string!(...)` (not `&str`). BYOND text macros
	/// are removed and non-UTF-8 bytes are replaced lossily.
	///
	/// # Errors
	///
	/// Returns an error if reading the variable fails or if the variable does
	/// not hold a string (no conversion is performed).
	pub fn get_string<S: Into<string::StringRef>>(&self, name: S) -> DMResult<String> {
		self.get(name)?.as_string()
	}

	/// Reads the variable `name` of this value as a [`List`](crate::List).
	///
	/// Must be called on BYOND's thread. `name` accepts a `StringRef`,
	/// `&StringRef`, or `byond_string!(...)` (not `&str`). The returned `List`
	/// refers to the same DM list (not a copy) and holds its own reference. See
	/// [`Value::as_list`].
	///
	/// # Errors
	///
	/// Returns an error if reading the variable fails or if the variable does
	/// not hold a list.
	pub fn get_list<S: Into<string::StringRef>>(&self, name: S) -> DMResult<list::List> {
		let var = self.get(name)?;
		var.as_list()
	}

	/// Writes `value` to the variable `name` of this value.
	///
	/// Must be called on BYOND's thread. `name` accepts a `StringRef`,
	/// `&StringRef`, or `byond_string!(...)` (not `&str`), and `value` accepts
	/// any type convertible with `Into<Value>`. Works on `Value::GLOBAL` and
	/// `Value::WORLD`.
	///
	/// # Errors
	///
	/// Returns an error if BYOND raises a runtime error while writing the
	/// variable (for example, writing a variable on `null`).
	pub fn set<S: Into<string::StringRef>, V: Into<Value>>(&self, name: S, value: V) -> DMResult<()> {
		let value = value.into();

		self.set_by_id(name.into().id(), value.raw)?;
		Ok(())
	}

	/// Returns the number held by this value.
	///
	/// Does not call into BYOND.
	///
	/// # Errors
	///
	/// Returns an error if this value is not a number (no conversion is
	/// performed from strings or other value kinds).
	pub fn as_number(&self) -> DMResult<f32> {
		match self.raw.tag {
			raw_types::values::ValueTag::Number => unsafe { Ok(self.raw.data.number) },
			_ => Err(runtime!("cannot interpret non-number value as a number"))
		}
	}

	/// Returns the plain text of a string value.
	///
	/// Reads BYOND's string table and must be called on BYOND's thread. BYOND
	/// text macros are removed and non-UTF-8 bytes are replaced lossily. Use
	/// [`Value::format`] to convert non-string values to text.
	///
	/// # Errors
	///
	/// Returns an error if this value is not a string (no conversion is
	/// performed).
	pub fn as_string(&self) -> DMResult<String> {
		match self.raw.tag {
			raw_types::values::ValueTag::String => unsafe { Ok(string::StringRef::from_id(self.raw.data.string).into()) },
			_ => Err(runtime!("cannot interpret non-string value as a String"))
		}
	}

	/// Returns this value as a [`List`](crate::List).
	///
	/// Any value accepted by DM's `islist()` succeeds. The returned `List`
	/// refers to the same DM list (not a copy) and holds its own reference.
	///
	/// # Errors
	///
	/// Returns an error if this value is not a list.
	pub fn as_list(&self) -> DMResult<list::List> {
		list::List::from_value(self)
	}

	/// Synchronously calls the proc `proc_name` on this value, with `null` for
	/// `usr`.
	///
	/// Must be called on BYOND's thread (calls into BYOND directly without
	/// checking the current thread). Underscores in `proc_name` are replaced
	/// with spaces before BYOND looks up the proc. Takes a temporary reference
	/// to each argument so the caller's values stay valid, and returns a
	/// `Value` owning the reference returned by BYOND.
	///
	/// A DM runtime error inside the called proc does not return `Err`. BYOND
	/// reports the runtime error as usual and this method returns whatever
	/// value the proc returned.
	///
	/// # Errors
	///
	/// Returns an error if `proc_name` contains a NUL byte or if BYOND refuses
	/// to invoke the proc (for example, an unknown proc name or a `null`
	/// receiver).
	pub fn call<S: AsRef<str>>(&self, proc_name: S, args: &[&Value]) -> DMResult {
		let mut ret = raw_types::values::Value {
			tag: raw_types::values::ValueTag::Null,
			data: raw_types::values::ValueData { id: 0 }
		};

		let name_ref = string::StringRef::new(&proc_name.as_ref().replace("_", " "))?;
		let mut raw_args: Vec<_> = args.iter().map(|e| e.raw).collect();

		unsafe {
			for v in args {
				raw_types::funcs::inc_ref_count(v.raw);
			}

			if raw_types::funcs::call_datum_proc_by_name(
				&mut ret,
				Value::NULL.raw,
				2,
				name_ref.id(),
				self.raw,
				raw_args.as_mut_ptr(),
				raw_args.len(),
				0,
				0
			) == 1
			{
				return Ok(Value::from_raw_owned(ret));
			}
		}

		Err(runtime!("proc call failed"))
	}

	/// Formats this value as a [`StringRef`](crate::StringRef), matching
	/// [`Value::format`].
	///
	/// Formats `null` as `"null"`, numbers with Rust's default `f32`
	/// formatting, strings as quoted Rust-escaped literals with text macros
	/// removed (not the unquoted string itself), and all other values using
	/// BYOND's text conversion. Must be called on BYOND's thread.
	///
	/// # Errors
	///
	/// Returns an error if BYOND's text conversion fails.
	pub fn to_dmstring(&self) -> DMResult<string::StringRef> {
		match self.raw.tag {
			raw_types::values::ValueTag::Null | raw_types::values::ValueTag::Number | raw_types::values::ValueTag::String => {
				return string::StringRef::new(format!("{}", self.raw).as_str())
			}

			_ => {}
		}

		let mut id = raw_types::strings::StringId(0);

		unsafe {
			if raw_types::funcs::to_string(&mut id, self.raw) != 1 {
				return Err(runtime!("to_string failed on {:?}", self));
			}
			Ok(string::StringRef::from_id(id))
		}
	}

	/// Formats this value as a Rust `String`, using BYOND's text conversion for
	/// complex values.
	///
	/// Formats `null` as `"null"`, numbers with Rust's default `f32`
	/// formatting, strings as quoted Rust-escaped literals with BYOND text
	/// macros removed, and all other values using BYOND's text conversion. Use
	/// `as_string` for an unquoted string value, or `to_dmstring` to get the
	/// result as a `StringRef`.
	///
	/// # Errors
	///
	/// Returns an error if BYOND's text conversion fails (possible only for
	/// values other than `null`, numbers, and strings).
	pub fn format(&self) -> DMResult<String> {
		match self.raw.tag {
			raw_types::values::ValueTag::Null | raw_types::values::ValueTag::Number | raw_types::values::ValueTag::String => {
				return Ok(format!("{}", self.raw))
			}

			_ => {}
		}

		let mut id = raw_types::strings::StringId(0);

		unsafe {
			if raw_types::funcs::to_string(&mut id, self.raw) != 1 {
				return Err(runtime!("to_string failed on {:?}", self));
			}
			Ok(String::from(string::StringRef::from_id(id)))
		}
	}

	/// Returns this value's DM type path as text (for example, `"/datum/foo"`).
	///
	/// Reads the value's `type` variable and must be called on BYOND's thread.
	///
	/// # Errors
	///
	/// Returns an error if the value has no `type` variable or if BYOND cannot
	/// convert it to text.
	///
	/// # Panics
	///
	/// Panics if called before the first initialization or after shutdown.
	pub fn type_path(&self) -> Result<String, runtime::Runtime> {
		self.get(crate::byond_string!("type"))?.format()
	}

	/// Returns `true` if this value's DM type path equals `type_path` exactly.
	///
	/// Compares the result of `type_path` with plain string equality, so
	/// subtypes do not match. Returns `false` if reading the type fails. Must
	/// be called on BYOND's thread.
	///
	/// # Panics
	///
	/// Panics if called before the first initialization or after shutdown.
	pub fn is_exact_type<S: AsRef<str>>(&self, type_path: S) -> bool {
		match self.type_path() {
			Err(_) => false,
			Ok(my_type) => my_type == type_path.as_ref()
		}
	}

	/// Returns `false` for `null` and the number `0`, and `true` for all other
	/// values.
	///
	/// Does not call into BYOND. Unlike DM's truthiness rules, an empty string
	/// returns `true`.
	pub fn is_truthy(&self) -> bool {
		match self.raw.tag {
			raw_types::values::ValueTag::Null => false,
			raw_types::values::ValueTag::Number => unsafe { self.raw.data.number != 0.0 },

			_ => true
		}
	}

	/// Creates a DM string `Value` from `string`, holding one reference.
	///
	/// Passes the UTF-8 bytes to BYOND unchanged without parsing text macros.
	/// Must be called on BYOND's thread while the library is initialized
	/// (calling before the first initialization dereferences a null function
	/// pointer). See [`StringRef::new`](crate::StringRef::new).
	///
	/// # Errors
	///
	/// Returns an error if `string` contains a NUL byte.
	///
	/// # Panics
	///
	/// Panics if BYOND fails to intern the string.
	pub fn from_string<S: AsRef<str>>(string: S) -> DMResult {
		let string = CString::new(string.as_ref()).map_err(|_| runtime!("cannot create string containing a NUL byte"))?;

		unsafe {
			let mut id = raw_types::strings::StringId(0);

			assert_eq!(raw_types::funcs::get_string_id(&mut id, string.as_ptr()), 1);

			Ok(Value::new(raw_types::values::ValueTag::String, raw_types::values::ValueData {
				string: id
			}))
		}
	}

	/// Creates a DM string `Value` from raw bytes, holding one reference.
	///
	/// Passes `data` to BYOND unchanged, so it does not need to be valid UTF-8
	/// and may contain BYOND's `0xFF` text-macro sequences. Must be called on
	/// BYOND's thread while the library is initialized (calling before the
	/// first initialization dereferences a null function pointer). See
	/// [`StringRef::from_bytes`](crate::StringRef::from_bytes).
	///
	/// # Errors
	///
	/// Returns an error if `data` contains a NUL byte.
	///
	/// # Panics
	///
	/// Panics if BYOND fails to intern the string.
	pub fn from_string_bytes(data: &[u8]) -> DMResult {
		let string = CString::new(data).map_err(|_| runtime!("cannot create string containing a NUL byte"))?;

		unsafe {
			let mut id = raw_types::strings::StringId(0);

			assert_eq!(raw_types::funcs::get_string_id(&mut id, string.as_ptr()), 1);

			Ok(Value::new(raw_types::values::ValueTag::String, raw_types::values::ValueData {
				string: id
			}))
		}
	}

	/// Wraps a raw BYOND value in a `Value` and increments its reference count.
	///
	/// Use this when borrowing a raw value owned by something else, such as a
	/// stack frame variable or a table slot. Dropping the returned `Value`
	/// releases the added reference.
	///
	/// # Safety
	///
	/// Must be called on BYOND's thread after the library has been initialized
	/// (before the first initialization, incrementing the reference count goes
	/// through a null function pointer), and `raw` must identify a value that
	/// currently exists in BYOND.
	pub unsafe fn from_raw_borrowed(raw: raw_types::values::Value) -> Self {
		Value::new(raw.tag, raw.data)
	}

	/// Wraps a raw BYOND value in a `Value` by taking ownership of the caller's
	/// existing reference.
	///
	/// Does not call into BYOND or increment the reference count. Dropping the
	/// returned `Value` calls into BYOND and releases one reference.
	///
	/// # Safety
	///
	/// The caller must own one BYOND reference to `raw` to transfer (for
	/// example, a return value from a BYOND call). Calling this on a borrowed
	/// raw value releases a reference still relied on elsewhere.
	pub const unsafe fn from_raw_owned(raw: raw_types::values::Value) -> Value {
		Value {
			raw,
			phantom: PhantomData {}
		}
	}

	/// Returns a copy of this value's raw tag and data without changing its
	/// reference count.
	///
	/// The returned `raw_types::values::Value` holds no BYOND reference and
	/// stays valid only while this `Value` or another reference keeps the
	/// object alive.
	pub const fn raw(&self) -> raw_types::values::Value {
		self.raw
	}
}

impl Clone for Value {
	fn clone(&self) -> Value {
		unsafe { Value::from_raw_borrowed(self.raw) }
	}
}

impl fmt::Display for Value {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.raw)
	}
}

impl fmt::Debug for Value {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{:?}", self.raw)
	}
}
