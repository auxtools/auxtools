use std::sync::Mutex;

use auxtools::*;

static REMEMBERED: Mutex<Option<WeakValue>> = Mutex::new(None);

#[hook("/proc/auxtest_weak_remember")]
fn test_weak_remember(someval: Value) {
	let weak = someval.downgrade()?;

	if weak.upgrade().is_none() {
		return Err(runtime!("test_weak_remember: Failed to upgrade weak reference to existing value"));
	}

	*REMEMBERED.lock().unwrap() = Some(weak);
	Ok(Value::from(true))
}

#[hook("/proc/auxtest_weak_upgrades")]
fn test_weak_upgrades() {
	let weak = REMEMBERED
		.lock()
		.unwrap()
		.take()
		.ok_or_else(|| runtime!("test_weak_upgrades: nothing remembered"))?;
	Ok(Value::from(weak.upgrade().is_some()))
}
