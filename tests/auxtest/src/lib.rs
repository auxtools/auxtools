use std::{
	cell::Cell,
	sync::{
		atomic::{AtomicBool, Ordering},
		Mutex
	}
};

use auxtools::*;

mod bytecode;
mod hooks;
mod lists;
mod procs;
mod raw_hooks;
mod strings;
mod tables;
mod turfs;
mod typed;
mod value_from;
mod weak;

fn ref_count(string: &StringRef) -> u32 {
	unsafe {
		let mut entry: *mut internals::raw_types::strings::StringEntry = std::ptr::null_mut();
		if internals::raw_types::funcs::get_string_table_entry(&mut entry, string.id()) != 1 {
			return u32::MAX;
		}
		(*entry).ref_count
	}
}

static COUNTER: ByondCell<Cell<u32>> = ByondCell::new(|| Cell::new(0));

#[hook("/proc/auxtest_inc_counter")]
fn inc_counter(byond: Byond) {
	let counter = COUNTER.get(byond)?;
	counter.set(counter.get() + 1);
	byond.value(counter.get())
}

byond_ffi_fn! {
	fn auxtest_out(msg: &str) {
		eprintln!("\n{}", msg);
	}
}

static FAIL_NEXT_INIT: AtomicBool = AtomicBool::new(false);

byond_ffi_fn! {
	fn auxtest_fail_next_init() {
		FAIL_NEXT_INIT.store(true, Ordering::Relaxed);
	}
}

byond_ffi_fn! {
	fn auxtest_names_cleared_by_failed_init(byond: Byond) -> String {
		match byond.world().get(byond_string!("name")) {
			Err(e) if e.kind() == ErrorKind::NoWorld => "SUCCESS".to_owned(),
			Err(e) => format!("reading with a byond_string! name after a failed init returned unexpected error: {}", e),
			Ok(_) => "a byond_string! name outlived a failed init".to_owned()
		}
	}
}

static LIBRARY_SHUTDOWN: Mutex<Option<String>> = Mutex::new(None);

#[shutdown(library)]
fn check_library_shutdown(byond: Byond) {
	let result = match byond.world().get("name") {
		Err(_) => "SUCCESS".to_owned(),
		Ok(_) => "variable read succeeded after auxtools_full_shutdown".to_owned()
	};
	*LIBRARY_SHUTDOWN.lock().unwrap() = Some(result);
}

byond_ffi_fn! {
	fn auxtest_library_shutdown() -> String {
		LIBRARY_SHUTDOWN.lock().unwrap().take().unwrap_or_else(|| "#[shutdown(library)] did not run".to_owned())
	}
}

#[init(world)]
fn fail_init_on_request(byond: Byond) -> Result<(), String> {
	if FAIL_NEXT_INIT.load(Ordering::Relaxed) {
		raw_hooks::hook_before_failed_init(byond);
		return Err("auxtest asked for this init to fail".to_owned());
	}
	Ok(())
}
