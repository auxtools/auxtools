//! BYOND's raw value layout.
//!
//! [`values::Value`] pairs a [`values::ValueTag`] with a 4-byte
//! [`values::ValueData`] payload. Because it is `Copy` and holds no BYOND
//! reference, a raw value can outlive the object it names and is meaningful
//! only within the world that produced it. Raw values are passed to the
//! `unsafe` constructors on [`Value`](crate::Value) and received by
//! [`RawProcHook`](crate::RawProcHook)s.

#[cfg_attr(not(feature = "internals"), allow(dead_code))]
pub(crate) mod funcs;
#[cfg_attr(not(feature = "internals"), allow(dead_code))]
pub(crate) mod lists;
#[cfg_attr(not(feature = "internals"), allow(dead_code))]
pub(crate) mod misc;
#[cfg_attr(not(feature = "internals"), allow(dead_code))]
pub(crate) mod procs;
#[cfg_attr(not(feature = "internals"), allow(dead_code))]
pub(crate) mod strings;
pub mod values;
