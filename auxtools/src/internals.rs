pub use ctor;

pub mod appearance_tables {
	pub use crate::appearance_tables::*;
}

pub mod bytecode {
	pub use crate::bytecode_manager::{bytecode_at, bytecode_changes, copy_code, own_code, remember_bytecode};
}

pub mod debug {
	pub use crate::debug::*;
}

pub mod procs {
	use crate::{raw_types::procs::ProcEntry, Byond, Proc, ProcId};

	pub const APART: u32 = crate::proc::APART;

	pub trait ProcInternals {
		fn entry(&self) -> *mut ProcEntry;
		unsafe fn bytecode_mut_ptr(&self) -> (*mut u32, u16);
		fn set_apart(&self);
	}

	impl ProcInternals for Proc {
		fn entry(&self) -> *mut ProcEntry {
			Proc::entry(self)
		}

		unsafe fn bytecode_mut_ptr(&self) -> (*mut u32, u16) {
			Proc::bytecode_mut_ptr(self)
		}

		fn set_apart(&self) {
			crate::proc::set_apart(self)
		}
	}

	pub fn set_overrides(byond: Byond, path: &str, procs: Vec<Proc>) {
		crate::proc::set_overrides(byond, path, procs)
	}

	pub fn add_to_table(byond: Byond, first: ProcId) {
		crate::proc::add_to_table(byond, first)
	}

	pub fn from_id(byond: Byond, id: ProcId) -> Option<Proc> {
		Proc::from_id(byond, id)
	}
}

pub mod held_releases {
	pub use crate::held_releases::{hold, release_held, HeldReleases};
}

pub mod testing {
	pub fn fail_next_process_init() {
		crate::FAIL_NEXT_PROCESS_INIT.store(true, std::sync::atomic::Ordering::Relaxed);
	}
}

pub mod instruction_hook {
	pub use crate::instruction_hook::*;
}

pub mod pointer {
	pub use crate::pointer::*;
}

pub mod raw_types {
	pub use crate::raw_types::values;

	pub mod funcs {
		pub use crate::raw_types::funcs::*;
	}

	pub mod lists {
		pub use crate::raw_types::lists::*;
	}

	pub mod misc {
		pub use crate::raw_types::misc::*;
	}

	pub mod procs {
		pub use crate::raw_types::procs::*;
	}

	pub mod strings {
		pub use crate::raw_types::strings::*;
	}
}

pub mod registry {
	#[doc(inline)]
	pub use crate::__registry_find as find;
	pub use crate::registry::*;
}

pub mod runtime_tables {
	pub use crate::runtime_tables::*;
}

pub mod version {
	pub use crate::version::*;
}

pub mod dm_index {
	use crate::{DMResult, IntoValue, List, Value};

	pub fn get(list: &List, index: &Value) -> DMResult {
		list.read(index)
	}

	pub fn set(list: &List, index: &Value, value: impl IntoValue) -> DMResult<()> {
		list.write(index, value)
	}
}
