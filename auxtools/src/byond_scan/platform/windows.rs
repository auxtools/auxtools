// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::LocatedModule;
use crate::byond_scan::module::AddressRange;
use std::ffi::{c_char, c_void, CStr};

const MODULE_NAME: &CStr = c"byondcore.dll";
const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
const IMAGE_SCN_MEM_WRITE: u32 = 0x8000_0000;
const DOS_E_LFANEW: usize = 0x3C;
const NT_NUMBER_OF_SECTIONS: usize = 0x06;
const NT_SIZE_OF_OPTIONAL_HEADER: usize = 0x14;
const NT_OPTIONAL_HEADER: usize = 0x18;
const NT_SIZE_OF_IMAGE: usize = 0x50;
const SECTION_HEADER_LEN: usize = 40;
const SECTION_VIRTUAL_SIZE: usize = 0x08;
const SECTION_VIRTUAL_ADDRESS: usize = 0x0C;
const SECTION_SIZE_OF_RAW_DATA: usize = 0x10;
const SECTION_CHARACTERISTICS: usize = 0x24;

unsafe extern "system" {
	fn GetModuleHandleA(name: *const c_char) -> usize;
	fn GetProcAddress(module: usize, name: *const c_char) -> *const c_void;
}

/// finds the loaded `byondcore.dll`. the whole image gets scanned, not just
/// the code, so a mask has to be unique across all of it. the PE headers
/// and the writable sections are in there as zeros.
pub fn locate() -> Option<LocatedModule> {
	let base = unsafe { GetModuleHandleA(MODULE_NAME.as_ptr()) };
	if base == 0 {
		return None;
	}
	scan_ranges(base)
}

pub fn find_export(sym: &CStr) -> *const c_void {
	let base = unsafe { GetModuleHandleA(MODULE_NAME.as_ptr()) };
	if base == 0 {
		return std::ptr::null();
	}
	unsafe { GetProcAddress(base, sym.as_ptr()) }
}

/// reads the PE headers by hand to learn which sections are executable and
/// which are writable. the `validation` checks need that.
fn scan_ranges(base: usize) -> Option<LocatedModule> {
	unsafe {
		let e_lfanew = ((base + DOS_E_LFANEW) as *const i32).read_unaligned();
		let nt = base + e_lfanew as usize;
		let section_count = ((nt + NT_NUMBER_OF_SECTIONS) as *const u16).read_unaligned() as usize;
		let optional_size = ((nt + NT_SIZE_OF_OPTIONAL_HEADER) as *const u16).read_unaligned() as usize;
		let len = ((nt + NT_SIZE_OF_IMAGE) as *const u32).read_unaligned() as usize;
		if len == 0 {
			return None;
		}
		let section_table = nt + NT_OPTIONAL_HEADER + optional_size;
		let mut executable = Vec::new();
		let mut writable = Vec::new();
		let mut image = vec![0u8; len];
		for index in 0..section_count {
			let section = section_table + index * SECTION_HEADER_LEN;
			let virtual_size = ((section + SECTION_VIRTUAL_SIZE) as *const u32).read_unaligned() as usize;
			let virtual_address = ((section + SECTION_VIRTUAL_ADDRESS) as *const u32).read_unaligned() as usize;
			let raw_size = ((section + SECTION_SIZE_OF_RAW_DATA) as *const u32).read_unaligned() as usize;
			let characteristics = ((section + SECTION_CHARACTERISTICS) as *const u32).read_unaligned();
			let size = virtual_size.max(raw_size);
			if size == 0 {
				continue;
			}
			let range = AddressRange::new(base + virtual_address, size);
			if characteristics & IMAGE_SCN_MEM_EXECUTE != 0 {
				executable.push(range);
			}
			if characteristics & IMAGE_SCN_MEM_WRITE != 0 {
				writable.push(range);
			} else if let Some(copy) = image.get_mut(virtual_address..) {
				let len = size.min(copy.len());
				let live = std::slice::from_raw_parts(range.start as *const u8, len);
				copy[..len].copy_from_slice(live);
			}
		}
		if executable.is_empty() || writable.is_empty() {
			return None;
		}
		Some(LocatedModule {
			base,
			range_start: base,
			scan_range: Box::leak(image.into_boxed_slice()),
			executable_ranges: Box::leak(executable.into_boxed_slice()),
			writable_ranges: Box::leak(writable.into_boxed_slice())
		})
	}
}
