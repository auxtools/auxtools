//! Plain `#[repr(C)]` types matching BYOND's internal value and ID layouts.
//!
//! This module exposes BYOND's raw value ([`values::Value`],
//! [`values::ValueTag`], and [`values::ValueData`]) and table index IDs
//! ([`procs::ProcId`], [`strings::StringId`], and [`strings::VariableId`]).
//! Every type here is `Copy` and holds no BYOND reference, so a raw value or
//! ID can outlive the object it names and is meaningful only in the world that
//! issued it.
//!
//! Constructing or inspecting these types does not call into BYOND, except
//! when formatting a raw string value with `Display` or `Debug`. That reads
//! BYOND's string table and must run on BYOND's thread while the library is
//! initialized.
//!
//! Most callers need these types only when converting to or from
//! [`crate::Value`] (with `Value::new`, `Value::from_raw_borrowed`, or
//! `Value::raw`) or `StringRef::from_id`.

#[doc(hidden)]
pub mod funcs;
#[doc(hidden)]
pub mod lists;
#[doc(hidden)]
pub mod misc;
pub mod procs;
pub mod strings;
pub mod values;
