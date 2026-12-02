use std::{
	ffi::{c_void, CStr},
	os::raw::c_char
};

use auxtools::*;
use byond_scan::find_export;

#[cfg(windows)]
const STDDEF_FN_SYMBOL: &CStr = c"?StdDefDM@DungBuilder@@QAEPADXZ";

#[cfg(unix)]
const STDDEF_FN_SYMBOL: &CStr = c"_ZN11DungBuilder8StdDefDMEv";

static mut STDDEF: Option<&'static str> = None;

#[init(library)]
fn stddef_init(_: Byond) -> Result<(), String> {
	let symbol = find_export(STDDEF_FN_SYMBOL);
	if symbol.is_null() {
		return Err("could not find built-in definitions export in BYOND's core library".into());
	}
	let stddef_fn: extern "C" fn(*const c_void) -> *const c_char = unsafe { std::mem::transmute(symbol) };

	unsafe {
		match CStr::from_ptr(stddef_fn(std::ptr::null())).to_str() {
			Ok(str) => {
				STDDEF = Some(str);
				crate::macros::set_builtin(crate::macros::builtin_macros(str));
			}
			Err(e) => {
				return Err(format!("BYOND built-in definitions are not valid UTF-8: {}", e));
			}
		}
	}

	Ok(())
}

pub fn get_stddef(_: Byond) -> Option<&'static str> {
	unsafe { STDDEF }
}
