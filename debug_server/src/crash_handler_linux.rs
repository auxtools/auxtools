use std::{
	ffi::c_void,
	ptr,
	sync::{
		atomic::{AtomicBool, Ordering},
		OnceLock
	}
};

use auxtools::{init, internals::raw_types, shutdown, Byond};
use auxtools_protocol::BreakpointReason;
use libc::{sigaction, SIGABRT, SIGBUS, SIGFPE, SIGILL, SIGSEGV};

const SIGNALS: [(i32, &str); 5] = [
	(SIGSEGV, "SIGSEGV"),
	(SIGBUS, "SIGBUS"),
	(SIGILL, "SIGILL"),
	(SIGFPE, "SIGFPE"),
	(SIGABRT, "SIGABRT")
];
static PREVIOUS: [OnceLock<sigaction>; SIGNALS.len()] = [const { OnceLock::new() }; SIGNALS.len()];
static REPORTING: AtomicBool = AtomicBool::new(false);

#[init(library)]
fn install(byond: Byond) -> Result<(), String> {
	let result = install_handlers();
	if result.is_err() {
		uninstall(byond);
	}
	result
}

fn install_handlers() -> Result<(), String> {
	unsafe {
		let mut action: sigaction = std::mem::zeroed();
		action.sa_sigaction = fault as *const () as usize;
		action.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
		for ((signal, name), slot) in SIGNALS.into_iter().zip(&PREVIOUS) {
			let mut old = std::mem::zeroed::<sigaction>();
			if sigaction(signal, ptr::null(), &mut old) != 0 {
				return Err(format!("cannot read {name} handler: {}", std::io::Error::last_os_error()));
			}
			if old.sa_sigaction == action.sa_sigaction || old.sa_sigaction == libc::SIG_IGN {
				continue;
			}
			if slot.get_or_init(|| old).sa_sigaction != old.sa_sigaction {
				continue;
			}
			if sigaction(signal, &action, ptr::null_mut()) != 0 {
				return Err(format!("cannot install {name} handler: {}", std::io::Error::last_os_error()));
			}
		}
	}
	Ok(())
}

#[shutdown(library)]
fn uninstall(_: Byond) {
	unsafe {
		for ((signal, _), slot) in SIGNALS.into_iter().zip(&PREVIOUS) {
			let Some(previous) = slot.get() else { continue };
			let mut current = std::mem::zeroed::<sigaction>();
			if sigaction(signal, ptr::null(), &mut current) == 0 && current.sa_sigaction == fault as *const () as usize {
				sigaction(signal, previous, ptr::null_mut());
			}
		}
	}
}

#[repr(C, align(16))]
struct ReportStack {
	space: [u8; 1024 * 1024],
	padding: [usize; 3],
	return_address: usize,
	index: usize,
	ip: usize,
	address: usize
}

static mut STACK: ReportStack = unsafe { std::mem::zeroed() };

unsafe extern "C" fn fault(signal: i32, info: *mut libc::siginfo_t, context: *mut c_void) {
	let Some(index) = SIGNALS.iter().position(|&(s, _)| s == signal) else {
		return;
	};
	let Some(previous) = PREVIOUS[index].get() else {
		libc::_exit(128 + signal)
	};
	if sigaction(signal, previous, ptr::null_mut()) != 0 {
		libc::_exit(128 + signal);
	}
	let hardware = (*info).si_code > 0;
	if (!hardware && signal != SIGABRT) || Byond::try_new().is_err() || REPORTING.swap(true, Ordering::Relaxed) {
		if !hardware {
			libc::raise(signal);
		}
		return;
	}

	let registers = &mut (*context.cast::<libc::ucontext_t>()).uc_mcontext.gregs;
	STACK.index = index;
	STACK.ip = registers[libc::REG_EIP as usize] as usize;
	STACK.address = if hardware { (*info).si_addr() as usize } else { 0 };
	const DIRECTION_FLAG: i32 = 1 << 10;
	registers[libc::REG_EFL as usize] &= !DIRECTION_FLAG;
	registers[libc::REG_ESP as usize] = (&raw mut STACK.return_address) as i32;
	registers[libc::REG_EIP as usize] = report as *const () as i32;
}

extern "C" fn report(index: usize, ip: usize, address: usize) -> ! {
	let (signal, name) = SIGNALS[index];
	let _ = auxtools::catch_panic(|| unsafe {
		if signal == SIGABRT {
			eprintln!("auxtools: native exception {name} at {ip:#x}");
		} else {
			eprintln!("auxtools: native exception {name} at {ip:#x}, fault address {address:#x}");
		}
		let ctx = *raw_types::funcs::CURRENT_EXECUTION_CONTEXT;
		let Some(frame) = ctx.as_ref() else { return };
		let Some(instance) = (*frame.proc_instance()).as_ref() else { return };
		if let Some(proc) = crate::proc_by_id(instance.proc) {
			eprintln!("auxtools: running {} at line {}", proc.path(), frame.line());
		}
		crate::on_server(|server| {
			server.handle_breakpoint(ctx, BreakpointReason::Runtime {
				message: "native exception".to_owned(),
				caught: false
			});
		});
	});
	unsafe {
		libc::raise(signal);
		libc::_exit(128 + signal);
	}
}

#[cfg(feature = "test-commands")]
#[no_mangle]
pub extern "C" fn auxtools_test_ill() -> ! {
	unsafe { std::arch::asm!("ud2", options(noreturn)) }
}

#[cfg(feature = "test-commands")]
#[no_mangle]
pub extern "C" fn auxtools_test_segv() -> ! {
	unsafe { std::arch::asm!("xor eax, eax", "mov eax, [eax]", "ud2", options(noreturn)) }
}
