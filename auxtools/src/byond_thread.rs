use std::sync::atomic::{AtomicUsize, Ordering};

static BYOND_THREAD: AtomicUsize = AtomicUsize::new(0);

#[cfg(windows)]
fn current() -> usize {
	#[link(name = "kernel32")]
	unsafe extern "system" {
		safe fn GetCurrentThreadId() -> u32;
	}
	GetCurrentThreadId() as usize
}

#[cfg(unix)]
fn current() -> usize {
	unsafe extern "C" {
		safe fn pthread_self() -> usize;
	}
	pthread_self()
}

pub(crate) fn record() {
	BYOND_THREAD.store(current(), Ordering::Relaxed);
}

#[track_caller]
pub(crate) fn assert_on_it(entry_point: &str) {
	assert!(
		current() == BYOND_THREAD.load(Ordering::Relaxed),
		"{} called off BYOND's thread or before auxtools is initialized",
		entry_point
	);
}
