use crate::{byond_string, raw_types, DMResult, StringRef, Value};
use std::{
	collections::hash_map::RandomState,
	hash::BuildHasher,
	sync::{
		atomic::{AtomicU64, Ordering::Relaxed},
		LazyLock
	}
};

type Id = (u64, u64);

struct Issuer {
	namespace: u64,
	next: AtomicU64
}

impl Issuer {
	fn new() -> Self {
		Self {
			namespace: RandomState::new().hash_one(std::process::id()),
			next: AtomicU64::new(1)
		}
	}

	fn issue(&self) -> Id {
		(self.namespace, self.next.fetch_add(1, Relaxed))
	}
}

static ISSUER: LazyLock<Issuer> = LazyLock::new(Issuer::new);

fn id_text((namespace, serial): Id) -> String {
	format!("{:x}-{}", namespace, serial)
}

fn parse_id(text: &[u8]) -> Option<Id> {
	let (namespace, serial) = std::str::from_utf8(text).ok()?.split_once('-')?;
	Some((u64::from_str_radix(namespace, 16).ok()?, serial.parse().ok()?))
}

fn id_of(val: &Value) -> Option<Id> {
	let text = StringRef::from_value(val.get(byond_string!("__auxtools_weakref_id")).ok()?)?;
	parse_id(text.as_bytes())
}

/// A non-owning weak reference to a DM datum.
///
/// `Copy`, `Send`, and `Sync`, so it can be stored in statics or sent across
/// threads without keeping the datum alive. Create one with `Value::downgrade`
/// and call [`WeakValue::upgrade`] only on BYOND's thread (this is not checked
/// at runtime).
///
/// Target datum types must declare `var/__auxtools_weakref_id` in DM so
/// auxtools can tag instances with a unique text ID, which is reused across
/// multiple auxtools libraries in the same world.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Mutex;
///
/// use auxtools::*;
///
/// static WATCHED: Mutex<Option<WeakValue>> = Mutex::new(None);
///
/// #[hook("/datum/proc/watch")]
/// fn watch() {
/// 	*WATCHED.lock().unwrap() = Some(src.downgrade()?);
/// 	Ok(Value::NULL)
/// }
///
/// #[hook("/proc/watched")]
/// fn watched() {
/// 	let weak = *WATCHED.lock().unwrap();
/// 	Ok(weak.map_or(Value::NULL, |w| w.upgrade_or_null()))
/// }
/// ```
#[derive(Copy, Clone)]
pub struct WeakValue {
	inner: raw_types::values::Value,
	id: Id
}

impl WeakValue {
	pub(crate) fn new(val: &Value) -> DMResult<Self> {
		if let Some(id) = id_of(val) {
			return Ok(Self { inner: val.raw, id });
		}

		let id = ISSUER.issue();
		val.set(byond_string!("__auxtools_weakref_id"), Value::from_string(id_text(id))?)?;
		Ok(Self { inner: val.raw, id })
	}

	/// Attempts to upgrade this weak reference to an owning `Value`.
	///
	/// Must be called on BYOND's thread. This is not checked at runtime, and
	/// calling it from another thread is unsound.
	///
	/// Returns `None` if the datum was deleted (even if another datum reused
	/// its slot) or if DM code changed its `__auxtools_weakref_id` variable.
	/// Use `upgrade_or_null` to receive `Value::NULL` instead of `None`.
	///
	/// # Panics
	///
	/// Panics if called after shutdown.
	pub fn upgrade(&self) -> Option<Value> {
		let unowned = std::mem::ManuallyDrop::new(unsafe { Value::from_raw_owned(self.inner) });
		if id_of(&unowned) != Some(self.id) {
			return None;
		}

		Some(unsafe { Value::from_raw_borrowed(self.inner) })
	}

	/// Upgrades this weak reference to an owning `Value`, returning
	/// `Value::NULL` if the datum is no longer valid.
	///
	/// Behaves like [`WeakValue::upgrade`] with `Value::NULL` in place of
	/// `None`. Must be called on BYOND's thread. This is not checked at
	/// runtime, and calling it from another thread is unsound.
	///
	/// # Panics
	///
	/// Panics if called after shutdown.
	pub fn upgrade_or_null(&self) -> Value {
		match self.upgrade() {
			Some(v) => v,
			None => Value::NULL
		}
	}
}

impl Value {
	/// Creates a [`WeakValue`] referencing this datum.
	///
	/// Must be called on BYOND's thread. Reads the datum's
	/// `__auxtools_weakref_id` variable and reuses its value if it already
	/// holds an ID in auxtools' format (from this or another auxtools library).
	/// Otherwise, overwrites the variable with a newly generated ID.
	///
	/// # Errors
	///
	/// Returns an error if reading or writing `__auxtools_weakref_id` fails,
	/// including when the datum does not declare that variable or when this
	/// value is not a datum or atom (such as a number, string, or `null`).
	///
	/// # Panics
	///
	/// Panics if called before the first initialization or after shutdown.
	pub fn downgrade(&self) -> DMResult<WeakValue> {
		WeakValue::new(self)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn ids_past_f32_precision_stay_distinct() {
		let namespace = Issuer::new().namespace;
		let ids = [1 << 24, (1 << 24) + 1, u32::MAX as u64 + 1].map(|serial| (namespace, serial));
		for id in ids {
			assert_eq!(
				parse_id(id_text(id).as_bytes()),
				Some(id),
				"parsing {:?} did not give back id {:?}",
				id_text(id),
				id
			);
		}
		assert_ne!(id_text(ids[0]), id_text(ids[1]));
	}

	#[test]
	fn a_second_library_never_reissues_an_adopted_id() {
		let (first, second) = (Issuer::new(), Issuer::new());
		let adopted = parse_id(id_text(first.issue()).as_bytes());
		let reissued = parse_id(id_text(second.issue()).as_bytes());
		assert_ne!(
			adopted, reissued,
			"the second library adopted the first library's id for a datum, then issued the same id to a new datum, which can reuse the slot"
		);
	}
}
