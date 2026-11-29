// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::byond_scan::module::AddressRange;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::{find_export, locate};

#[cfg(not(target_os = "windows"))]
mod linux;
#[cfg(not(target_os = "windows"))]
pub use linux::{find_export, locate};

pub(crate) struct LocatedModule {
	pub base: usize,
	pub range_start: usize,
	pub scan_range: &'static [u8],
	pub executable_ranges: &'static [AddressRange],
	pub writable_ranges: &'static [AddressRange]
}
