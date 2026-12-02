use std::sync::atomic::{AtomicU8, Ordering};

use ::inventory;

#[derive(PartialEq, Clone, Copy)]
#[repr(u8)]
pub enum InitLevel {
	Full,
	Partial,
	None
}

static REQUIRED_INIT: AtomicU8 = AtomicU8::new(InitLevel::Full as u8);

pub fn get_init_level() -> InitLevel {
	match REQUIRED_INIT.load(Ordering::Relaxed) {
		0 => InitLevel::Full,
		1 => InitLevel::Partial,
		_ => InitLevel::None
	}
}

pub fn set_init_level(level: InitLevel) {
	REQUIRED_INIT.store(level as u8, Ordering::Relaxed);
}

pub type InitFunc = fn() -> Result<(), String>;

pub struct FullInitFunc(pub InitFunc);

pub struct PartialInitFunc(pub InitFunc);

pub struct PartialShutdownFunc(pub fn());

pub struct FullShutdownFunc(pub fn());

inventory::collect!(FullInitFunc);
inventory::collect!(PartialInitFunc);
inventory::collect!(PartialShutdownFunc);
inventory::collect!(FullShutdownFunc);

pub fn run_full_init() -> Result<(), String> {
	for func in inventory::iter::<FullInitFunc> {
		func.0()?;
	}

	Ok(())
}

pub fn run_partial_init() -> Result<(), String> {
	for func in inventory::iter::<PartialInitFunc> {
		func.0()?;
	}

	Ok(())
}

pub fn run_partial_shutdown() {
	for func in inventory::iter::<PartialShutdownFunc> {
		let _ = crate::catch_panic(func.0);
	}
}

pub fn run_full_shutdown() {
	for func in inventory::iter::<FullShutdownFunc> {
		let _ = crate::catch_panic(func.0);
	}
}
