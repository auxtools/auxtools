use crate::*;
use std::{ffi::CStr, fmt};

pub(crate) fn text_of(bytes: &[u8]) -> String {
	if !bytes.contains(&0xFF) {
		return String::from_utf8_lossy(bytes).into_owned();
	}
	let mut text = Vec::with_capacity(bytes.len());
	let mut iter = bytes.iter();
	while let Some(&byte) = iter.next() {
		if byte == 0xFF {
			iter.next();
		} else {
			text.push(byte);
		}
	}
	String::from_utf8_lossy(&text).into_owned()
}

/// A reference-counted handle to a BYOND string.
///
/// Holds one BYOND reference and is neither `Send` nor `Sync`, like
/// [`Value`]. Stored handles are not released automatically at shutdown, so do
/// not keep a `StringRef` past the hook that created it or across a shutdown.
///
/// `String::from` extracts plain text with BYOND text macros removed and
/// non-UTF-8 bytes replaced lossily. `Display` (`to_string`) and `Debug`
/// format a quoted DM string literal with escape sequences and spelled-out
/// macros. [`StringRef::as_bytes`] borrows the raw bytes for the lifetime of
/// the `StringRef`.
///
/// `new` and `from_bytes` return `Err` if the input contains a NUL byte. There
/// is no `From<&str>` implementation, so APIs accepting `Into<StringRef>`
/// require a `StringRef`, `&StringRef`, or [`byond_string!`].
///
/// # Examples
///
/// ```no_run
/// use auxtools::*;
///
/// #[hook("/proc/world_name")]
/// fn world_name() {
/// 	let name = Value::WORLD.get_string(byond_string!("name"))?;
/// 	Value::from_string(format!("World: {name}"))
/// }
/// ```
pub struct StringRef {
	pub(crate) value: Value
}

impl StringRef {
	/// Creates a BYOND string from `string`, taking one reference.
	///
	/// Passes the UTF-8 bytes to BYOND unchanged without parsing text macros.
	/// Must be called on BYOND's thread while the library is initialized
	/// (calling before the first initialization dereferences a null function
	/// pointer).
	///
	/// # Errors
	///
	/// Returns an error if `string` contains a NUL byte.
	///
	/// # Panics
	///
	/// Panics if BYOND fails to intern the string.
	pub fn new(string: &str) -> DMResult<Self> {
		Ok(StringRef {
			value: Value::from_string(string)?
		})
	}

	/// Creates a BYOND string from raw bytes, taking one reference.
	///
	/// Passes `data` to BYOND unchanged, so it does not need to be valid UTF-8
	/// and may contain BYOND's `0xFF` text-macro sequences (as returned by
	/// `StringRef::as_bytes`). Must be called on BYOND's thread while the
	/// library is initialized (calling before the first initialization
	/// dereferences a null function pointer).
	///
	/// # Errors
	///
	/// Returns an error if `data` contains a NUL byte.
	///
	/// # Panics
	///
	/// Panics if BYOND fails to intern the string.
	pub fn from_bytes(data: &[u8]) -> DMResult<Self> {
		Ok(StringRef {
			value: Value::from_string_bytes(data)?
		})
	}

	/// Converts `value` into a `StringRef` if it holds a string, transferring
	/// its reference.
	///
	/// Returns `None` and drops `value` for any non-string value.
	pub fn from_value(value: Value) -> Option<Self> {
		if value.raw.tag != raw_types::values::ValueTag::String {
			return None;
		}

		Some(StringRef { value })
	}

	/// Creates a `StringRef` from a BYOND string ID, taking a new reference.
	///
	/// # Safety
	///
	/// Must be called on BYOND's thread after the library has been initialized
	/// (before the first initialization, the call goes through a null function
	/// pointer), and `id` must refer to a currently live entry in BYOND's
	/// string table.
	pub unsafe fn from_id(id: raw_types::strings::StringId) -> Self {
		StringRef {
			value: Value::from_raw_borrowed(raw_types::values::Value {
				tag: raw_types::values::ValueTag::String,
				data: raw_types::values::ValueData { string: id }
			})
		}
	}

	/// Returns the name of the variable identified by `id` as a `StringRef`,
	/// taking a new reference.
	///
	/// # Safety
	///
	/// Must be called on BYOND's thread while the library is initialized (the
	/// variable-name table pointer is null before the first initialization and
	/// after shutdown), and `id` must be less than BYOND's variable count.
	pub unsafe fn from_variable_id(id: raw_types::strings::VariableId) -> Self {
		let string_id = *(*raw_types::funcs::VARIABLE_NAME_ENTRIES).add(id.0 as usize);

		StringRef {
			value: Value::from_raw_borrowed(raw_types::values::Value {
				tag: raw_types::values::ValueTag::String,
				data: raw_types::values::ValueData { string: string_id }
			})
		}
	}

	/// Returns this string's [`raw_types::strings::StringId`] in BYOND's string
	/// table.
	///
	/// Does not call into BYOND. The returned ID remains valid only while this
	/// `StringRef` or another reference keeps the string alive.
	pub const fn id(&self) -> raw_types::strings::StringId {
		unsafe { self.value.raw.data.string }
	}

	/// Returns the string's raw bytes as stored by BYOND, without the
	/// terminating NUL byte.
	///
	/// Reads BYOND's string table and must be called on BYOND's thread. The
	/// bytes are not guaranteed to be UTF-8 and include BYOND's `0xFF`
	/// text-macro sequences. Use `String::from` to extract plain text instead.
	///
	/// # Panics
	///
	/// Panics if BYOND's string table has no entry for this string's ID
	/// (possible only with an invalid `StringRef`).
	pub fn as_bytes(&self) -> &[u8] {
		unsafe {
			let id = self.value.raw.data.string;
			let mut entry: *mut raw_types::strings::StringEntry = std::ptr::null_mut();
			assert_eq!(raw_types::funcs::get_string_table_entry(&mut entry, id), 1);
			CStr::from_ptr((*entry).data).to_bytes()
		}
	}
}

impl Clone for StringRef {
	fn clone(&self) -> Self {
		StringRef { value: self.value.clone() }
	}
}

impl fmt::Display for StringRef {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{:?}", self)
	}
}

impl fmt::Debug for StringRef {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let mut format = vec![];

		let mut iter = self.as_bytes().iter();

		while let Some(&byte) = iter.next() {
			if byte == 0xFF {
				format.extend_from_slice(match iter.next() {
					None => break,
					Some(1) | Some(2) | Some(3) | Some(4) => b"[]",
					Some(5) => b"[]\\th",
					Some(6) => b"\\a",
					Some(7) => b"\\A",
					Some(8) => b"\\the",
					Some(9) => b"\\The",
					Some(10) => b"\\he",
					Some(11) => b"\\He",
					Some(12) => b"\\his",
					Some(13) => b"\\His",
					Some(14) => b"\\hers",
					Some(15) => b"\\Hers",
					Some(16) => b"\\him ",
					Some(17) => b"\\himself",
					Some(18) => b"\\... ",
					Some(19) => b"\\n",
					Some(20) => b"\\s ",
					Some(21) => b"\\proper ",
					Some(22) => b"\\improper ",
					Some(23) => b"\\bold ",
					Some(24) => b"\\italic ",
					Some(25) => b"\\underline ",
					Some(26) => b"\\strike ",
					Some(27) => b"\\font",
					Some(28) => b"\\color",
					Some(29) => b"\\font",
					Some(30) => b"\\color",
					Some(31) => b"\\red ",
					Some(32) => b"\\green ",
					Some(33) => b"\\blue ",
					Some(34) => b"\\black ",
					Some(35) => b"\\white ",
					Some(36) => b"\\yellow ",
					Some(37) => b"\\cyan ",
					Some(38) => b"\\magenta ",
					Some(39) => b"\\beep ",
					Some(40) => b"\\link",
					Some(41) => b" \\link",
					Some(42) => b"\\ref[]",
					Some(43) => b"\\icon[]",
					Some(44) => b"\\roman[]",
					Some(45) => b"\\Roman[]",
					Some(_) => b"[UNKNOWN FORMAT SPECIFIER]"
				});
				continue;
			}

			if byte == b'\n' {
				format.extend_from_slice(b"\\n");
				continue;
			}

			if byte == b'\r' {
				format.extend_from_slice(b"\\r");
				continue;
			}

			if byte == b'\\' || byte == b'[' || byte == b']' || byte == b'"' {
				format.push(b'\\');
			}

			format.push(byte);
		}

		write!(f, "\"{}\"", String::from_utf8_lossy(&format))
	}
}

impl From<&StringRef> for StringRef {
	fn from(string: &StringRef) -> StringRef {
		string.to_owned()
	}
}

impl From<&StringRef> for String {
	fn from(string: &StringRef) -> String {
		unsafe {
			let id = string.value.raw.data.string;
			let mut entry: *mut raw_types::strings::StringEntry = std::ptr::null_mut();
			assert_eq!(raw_types::funcs::get_string_table_entry(&mut entry, id), 1);
			text_of(CStr::from_ptr((*entry).data).to_bytes())
		}
	}
}

impl From<StringRef> for String {
	fn from(string: StringRef) -> String {
		String::from(&string)
	}
}

impl From<StringRef> for Value {
	fn from(string: StringRef) -> Self {
		string.value
	}
}

impl From<&StringRef> for Value {
	fn from(string: &StringRef) -> Self {
		string.value.clone()
	}
}
