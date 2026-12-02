mod assemble_env;
mod client_script;
mod code_index;
mod connection;
mod console;
mod coverage;
mod guest_key;
mod hot_reload;
mod instruction_hooking;
mod journal;
mod launched;
mod macros;
mod profiler;
mod resource_reload;
mod server;
mod skin;
mod stddef;
mod unnamed;
mod waker;
mod world_resources;

#[cfg(windows)]
mod crash_handler_windows;

#[cfg(windows)]
mod socket_hold_windows;

use std::{
	any::Any,
	cell::UnsafeCell,
	rc::Rc,
	sync::{
		atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering},
		Mutex, PoisonError
	}
};

pub(crate) use ::instruction_hooking::disassemble_env::DisassembleEnv;
use ::instruction_hooking::InstructionHook;
use auxtools::{internals::raw_types, *};

static DEBUG_SERVER: ByondCell<UnsafeCell<Option<server::Server>>> = ByondCell::new(|| UnsafeCell::new(None));

static SERVER_HELD: AtomicBool = AtomicBool::new(false);

static SERVER_LENT: AtomicPtr<server::Server> = AtomicPtr::new(std::ptr::null_mut());

pub static WORLD_ENDS: AtomicU32 = AtomicU32::new(0);

pub struct WorldEnded;

pub(crate) fn byond() -> Byond {
	match Byond::try_new() {
		Ok(byond) => byond,
		Err(e) => panic!("the debug server reached BYOND {}", e)
	}
}

pub(crate) fn proc_by_id(id: ProcId) -> Option<Proc> {
	auxtools::internals::procs::from_id(byond(), id)
}

pub(crate) fn entry(list: &List, index: impl IntoValue) -> DMResult {
	auxtools::internals::dm_index::get(list, &index.into_value(list.byond())?)
}

pub(crate) fn set_entry(list: &List, index: impl IntoValue, value: impl IntoValue) -> DMResult<()> {
	auxtools::internals::dm_index::set(list, &index.into_value(list.byond())?, value)
}

pub(crate) fn world_byond() -> dmasm::ByondVersion {
	let (major, build) = auxtools::internals::version::get();
	dmasm::ByondVersion::new(major, build)
}

static PANICS_IN_A_ROW: AtomicU32 = AtomicU32::new(0);

const LOST: u32 = 3;

const LOST_REASON: &str = "the debugger stopped after panicking repeatedly";

static GIVING_UP: Mutex<Option<String>> = Mutex::new(None);

fn lost() -> bool {
	PANICS_IN_A_ROW.load(Ordering::Relaxed) >= LOST
}

pub(crate) fn server_held() -> bool {
	SERVER_HELD.load(Ordering::Relaxed)
}

fn free_server() -> Option<&'static mut server::Server> {
	if server_held() {
		return None;
	}
	let byond = Byond::try_new().ok()?;
	unsafe { (*DEBUG_SERVER.get(byond).ok()?.get()).as_mut() }
}

pub(crate) fn guard<R>(work: impl FnOnce() -> R) -> Result<R, String> {
	if lost() {
		return Err(LOST_REASON.to_owned());
	}
	let done = auxtools::catch_panic(work);
	settle(done, free_server)
}

pub(crate) fn guard_server<R>(server: &mut server::Server, work: impl FnOnce(&mut server::Server) -> R) -> Result<R, String> {
	if lost() {
		return Err(LOST_REASON.to_owned());
	}
	let ends = WORLD_ENDS.load(Ordering::Relaxed);
	let held = SERVER_HELD.swap(true, Ordering::Relaxed);
	let done = auxtools::catch_panic(|| work(&mut *server));
	let settled = settle(done, || Some(&mut *server));
	if !held {
		if WORLD_ENDS.load(Ordering::Relaxed) == ends {
			if let Some(reason) = GIVING_UP.lock().unwrap_or_else(PoisonError::into_inner).take() {
				give_up(server, reason);
			}
		}
		SERVER_HELD.store(false, Ordering::Relaxed);
		instruction_hooking::rearm_stepped_over_while_held();
	}
	settled
}

pub(crate) fn on_server<R>(work: impl FnOnce(&mut server::Server) -> R) -> Option<R> {
	Byond::try_new().ok()?;
	if let Some(server) = free_server() {
		return guard_server(server, work).ok();
	}
	let ends = WORLD_ENDS.load(Ordering::Relaxed);
	let lent = SERVER_LENT.swap(std::ptr::null_mut(), Ordering::Relaxed);
	let server = unsafe { lent.as_mut() }?;
	let done = guard_server(server, work).ok();
	if WORLD_ENDS.load(Ordering::Relaxed) == ends {
		SERVER_LENT.store(lent, Ordering::Relaxed);
	}
	done
}

pub(crate) fn lend<R>(server: &mut server::Server, work: impl FnOnce() -> R) -> R {
	struct Returned(*mut server::Server);
	impl Drop for Returned {
		fn drop(&mut self) {
			SERVER_LENT.store(self.0, Ordering::Relaxed);
		}
	}
	let _returned = Returned(SERVER_LENT.swap(std::ptr::from_mut(server), Ordering::Relaxed));
	work()
}

fn settle<'a, R>(done: Result<R, Box<dyn Any + Send>>, server: impl FnOnce() -> Option<&'a mut server::Server>) -> Result<R, String> {
	let payload = match done {
		Ok(done) => {
			if (1..LOST).contains(&PANICS_IN_A_ROW.load(Ordering::Relaxed)) {
				PANICS_IN_A_ROW.store(0, Ordering::Relaxed);
			}
			return Ok(done);
		}
		Err(payload) => payload
	};
	if payload.is::<WorldEnded>() {
		return Err("the world shut down".to_owned());
	}
	let panic = auxtools::panic_message(&*payload);
	let message = format!("the debugger panicked: {}", panic);
	if lost() {
		return Err(message);
	}
	let panics = PANICS_IN_A_ROW.fetch_add(1, Ordering::Relaxed) + 1;
	let mut server = server();
	let recovered = auxtools::catch_panic(|| {
		if let Some(server) = server.as_deref_mut() {
			server.recover_from_panic();
		}
	});
	if recovered.is_err() || panics >= LOST {
		PANICS_IN_A_ROW.store(LOST, Ordering::Relaxed);
		eprintln!("auxtools: {}. The world keeps running without it.", LOST_REASON);
		let _ = auxtools::catch_panic(instruction_hooking::unhook_all);
		let reason = format!("{}. The last panic was: {}", LOST_REASON, panic);
		match server {
			Some(server) => give_up(server, reason),
			None => *GIVING_UP.lock().unwrap_or_else(PoisonError::into_inner) = Some(reason)
		}
	}
	Err(message)
}

fn give_up(server: &mut server::Server, reason: String) {
	server.stepping.stop();
	let _ = auxtools::catch_panic(|| server.give_up(reason));
}

#[shutdown(world)]
fn debugger_shutdown(byond: Byond) {
	WORLD_ENDS.fetch_add(1, Ordering::Relaxed);
	SERVER_HELD.store(false, Ordering::Relaxed);
	SERVER_LENT.store(std::ptr::null_mut(), Ordering::Relaxed);
	GIVING_UP.lock().unwrap_or_else(PoisonError::into_inner).take();
	if let Ok(server) = DEBUG_SERVER.get(byond) {
		unsafe { (*server.get()).take() };
	}
}

struct DebugServerInstructionHook;

impl InstructionHook for DebugServerInstructionHook {
	#[inline]
	fn handle_instruction(&self, byond: Byond, ctx: *mut raw_types::procs::ExecutionContext) {
		if server_held() {
			coverage::enter(byond, ctx);
			overhear(byond, ctx);
			return;
		}
		let Some(debug_server) = DEBUG_SERVER.get(byond).ok().and_then(|server| unsafe { (*server.get()).as_mut() }) else {
			return;
		};
		coverage::enter(byond, ctx);
		if instruction_hooking::passes(byond, debug_server, ctx) {
			if ::instruction_hooking::hook_count(byond) == 1 {
				instruction_hooking::rest(byond, debug_server);
			}
			return;
		}
		attend(byond, debug_server, ctx);
	}
}

#[inline(never)]
fn attend(byond: Byond, debug_server: &mut server::Server, ctx: *mut raw_types::procs::ExecutionContext) {
	auxtools::internals::instruction_hook::hear_all();
	let attended = guard_server(debug_server, |debug_server| {
		profiler::enter(byond, ctx, false);
		debug_server.handle_instruction(ctx);
	});
	if attended.is_err() && lost() && ::instruction_hooking::hook_count(byond) == 1 {
		auxtools::internals::instruction_hook::hear_only(&[]);
	}
}

#[inline(never)]
fn overhear(byond: Byond, ctx: *mut raw_types::procs::ExecutionContext) {
	auxtools::internals::instruction_hook::hear_all();
	let _ = guard(|| {
		profiler::enter(byond, ctx, true);
		instruction_hooking::runs_while_held(ctx);
	});
}

fn install_server(byond: Byond, server: server::Server) {
	if let Ok(slot) = DEBUG_SERVER.get(byond) {
		unsafe { *slot.get() = Some(server) };
	}
	auxtools::internals::instruction_hook::hear_all();
	::instruction_hooking::add_hook(byond, Rc::new(DebugServerInstructionHook));
}

#[cfg(test)]
mod tests {
	use super::{guard, lost, WorldEnded, LOST, LOST_REASON};

	#[test]
	fn guard_ends_panics_and_stops_a_debugger_that_keeps_panicking() {
		assert_eq!(guard(|| 1), Ok(1));
		let panicked = Err("the debugger panicked: no good".to_owned());
		assert_eq!(guard(|| panic!("no {}", "good")), panicked);

		for _ in 0..LOST {
			let ended: Result<(), _> = guard(|| std::panic::resume_unwind(Box::new(WorldEnded)));
			assert_eq!(ended, Err("the world shut down".to_owned()));
		}
		assert!(!lost());

		for _ in 0..LOST {
			assert_eq!(guard(|| panic!("no good")), panicked);
			assert_eq!(guard(|| 2), Ok(2));
		}
		assert!(!lost());

		for _ in 0..LOST {
			assert_eq!(guard(|| panic!("no good")), panicked);
		}
		assert!(lost());
		let mut ran = false;
		assert_eq!(guard(|| ran = true), Err(LOST_REASON.to_owned()));
		assert!(!ran);
	}
}
