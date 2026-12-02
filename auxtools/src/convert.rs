use crate::{Byond, DMResult, List, StringRef, Value};

/// A Rust value that can be converted into a DM [`Value`].
///
/// Implemented for [`Value`] and `&Value`, `()` (`null`), `f32`, `i32`, `u32`,
/// and `bool` (numbers, with `true` as `1`), `&str`, `&String`, and `String`
/// (DM strings), [`List`] and `&List`, [`StringRef`] and `&StringRef`,
/// `Option<T>` (`null` for `None`), and `Vec<T>` (a new DM list). Because DM
/// numbers are `f32`, an `i32` or `u32` past 2<sup>24</sup> loses precision.
///
/// Use [`Byond::value`] to perform a conversion directly. Methods that store
/// or pass values, such as [`Value::set`], [`List::append`], and
/// [`Value::call`], accept any `IntoValue`.
pub trait IntoValue {
	/// Converts `self` into a [`Value`].
	///
	/// # Errors
	///
	/// Returns an error if BYOND cannot create the value (for example, when a
	/// string contains a NUL byte).
	fn into_value(self, byond: Byond) -> DMResult<Value>;
}

impl IntoValue for Value {
	fn into_value(self, _: Byond) -> DMResult<Value> {
		Ok(self)
	}
}

impl IntoValue for &Value {
	fn into_value(self, _: Byond) -> DMResult<Value> {
		Ok(self.clone())
	}
}

impl IntoValue for () {
	fn into_value(self, byond: Byond) -> DMResult<Value> {
		Ok(byond.null())
	}
}

impl IntoValue for f32 {
	fn into_value(self, byond: Byond) -> DMResult<Value> {
		Ok(byond.number(self))
	}
}

impl IntoValue for i32 {
	fn into_value(self, byond: Byond) -> DMResult<Value> {
		Ok(byond.number(self as f32))
	}
}

impl IntoValue for u32 {
	fn into_value(self, byond: Byond) -> DMResult<Value> {
		Ok(byond.number(self as f32))
	}
}

impl IntoValue for bool {
	fn into_value(self, byond: Byond) -> DMResult<Value> {
		Ok(byond.number(if self { 1.0 } else { 0.0 }))
	}
}

impl IntoValue for &str {
	fn into_value(self, byond: Byond) -> DMResult<Value> {
		byond.string(self)
	}
}

impl IntoValue for &String {
	fn into_value(self, byond: Byond) -> DMResult<Value> {
		byond.string(self)
	}
}

impl IntoValue for String {
	fn into_value(self, byond: Byond) -> DMResult<Value> {
		byond.string(self)
	}
}

impl IntoValue for List {
	fn into_value(self, _: Byond) -> DMResult<Value> {
		Ok(self.into())
	}
}

impl IntoValue for &List {
	fn into_value(self, _: Byond) -> DMResult<Value> {
		Ok(self.into())
	}
}

impl IntoValue for StringRef {
	fn into_value(self, _: Byond) -> DMResult<Value> {
		Ok(self.into())
	}
}

impl IntoValue for &StringRef {
	fn into_value(self, _: Byond) -> DMResult<Value> {
		Ok(self.into())
	}
}

impl<T: IntoValue> IntoValue for Option<T> {
	fn into_value(self, byond: Byond) -> DMResult<Value> {
		match self {
			Some(value) => value.into_value(byond),
			None => Ok(byond.null())
		}
	}
}

impl<T: IntoValue> IntoValue for Vec<T> {
	fn into_value(self, byond: Byond) -> DMResult<Value> {
		let list = byond.new_list_with_len(0)?;
		for item in self {
			list.append(item)?;
		}
		Ok(list.into())
	}
}

/// Arguments passed to a DM proc call.
///
/// Implemented for `()` (no arguments), tuples of up to eight [`IntoValue`]s,
/// arrays and array references of `IntoValue`s, and slices and `Vec`s of
/// `IntoValue`s for argument lists whose length is determined at run time.
///
/// # Examples
///
/// ```no_run
/// # use auxtools::*;
/// # fn example(proc: Proc, target: Value) -> DMResult {
/// proc.call(())?;
/// proc.call((1.0, "two", &target))?;
/// proc.call([&target, &target])?;
/// # Ok(target)
/// # }
/// ```
pub trait IntoArgs {
	/// Converts `self` into a list of argument values.
	///
	/// # Errors
	///
	/// Returns an error if any argument cannot be converted into a [`Value`].
	fn into_args(self, byond: Byond) -> DMResult<Vec<Value>>;
}

impl IntoArgs for () {
	fn into_args(self, _: Byond) -> DMResult<Vec<Value>> {
		Ok(Vec::new())
	}
}

macro_rules! tuple_args {
	($($name:ident)+) => {
		impl<$($name: IntoValue),+> IntoArgs for ($($name,)+) {
			#[allow(non_snake_case)]
			fn into_args(self, byond: Byond) -> DMResult<Vec<Value>> {
				let ($($name,)+) = self;
				Ok(vec![$($name.into_value(byond)?),+])
			}
		}
	};
}

tuple_args!(A);
tuple_args!(A B);
tuple_args!(A B C);
tuple_args!(A B C D);
tuple_args!(A B C D E);
tuple_args!(A B C D E F);
tuple_args!(A B C D E F G);
tuple_args!(A B C D E F G H);

impl<T: IntoValue, const N: usize> IntoArgs for [T; N] {
	fn into_args(self, byond: Byond) -> DMResult<Vec<Value>> {
		self.into_iter().map(|arg| arg.into_value(byond)).collect()
	}
}

impl<T: IntoValue + Clone, const N: usize> IntoArgs for &[T; N] {
	fn into_args(self, byond: Byond) -> DMResult<Vec<Value>> {
		self.as_slice().into_args(byond)
	}
}

impl<T: IntoValue + Clone> IntoArgs for &[T] {
	fn into_args(self, byond: Byond) -> DMResult<Vec<Value>> {
		self.iter().map(|arg| arg.clone().into_value(byond)).collect()
	}
}

impl<T: IntoValue> IntoArgs for Vec<T> {
	fn into_args(self, byond: Byond) -> DMResult<Vec<Value>> {
		self.into_iter().map(|arg| arg.into_value(byond)).collect()
	}
}
