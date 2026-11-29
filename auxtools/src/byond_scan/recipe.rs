// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::byond_scan::{
	disasm::{self, OperandSelect, RegMemDispSelect},
	error::{Error, Result},
	module::Module,
	signature::{Signature, SignatureTreatment}
};
use std::ffi::CStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VersionRange {
	pub min: u32,
	pub max: u32
}

impl VersionRange {
	pub const ALL: Self = Self { min: 0, max: u32::MAX };

	#[must_use]
	pub const fn only(build: u32) -> Self {
		Self { min: build, max: build }
	}

	#[must_use]
	pub const fn from(min: u32) -> Self {
		Self { min, max: u32::MAX }
	}

	#[must_use]
	pub const fn contains(&self, build: u32) -> bool {
		self.min <= build && build <= self.max
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
	Export(&'static CStr),
	Signature(SignatureTreatment, &'static str),
	From(&'static str)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extract {
	Entry,
	AbsMem(OperandSelect),
	RegMemDisp(RegMemDispSelect),
	RegMemDispAfterAbsMem { after: &'static str, select: RegMemDispSelect },
	Offset(isize)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
	pub name: &'static str,
	pub versions: VersionRange,
	pub anchor: Anchor,
	pub hops: &'static [usize],
	pub extract: Extract
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRecipe {
	pub value: usize,
	pub extraction_address: usize
}

const fn str_eq(a: &str, b: &str) -> bool {
	let (a, b) = (a.as_bytes(), b.as_bytes());
	if a.len() != b.len() {
		return false;
	}
	let mut i = 0;
	while i < a.len() {
		if a[i] != b[i] {
			return false;
		}
		i += 1;
	}
	true
}

#[must_use]
pub const fn defines(recipes: &[Recipe], name: &str) -> bool {
	let mut i = 0;
	while i < recipes.len() {
		if str_eq(recipes[i].name, name) {
			return true;
		}
		i += 1;
	}
	false
}

pub fn resolve_recipe(module: &Module, recipe: &Recipe, resolved: impl Fn(&str) -> Option<usize>) -> Result<usize> {
	resolve_recipe_with_trace(module, recipe, resolved).map(|result| result.value)
}

pub fn resolve_recipe_with_trace(module: &Module, recipe: &Recipe, resolved: impl Fn(&str) -> Option<usize>) -> Result<ResolvedRecipe> {
	let mut addr = match &recipe.anchor {
		Anchor::Export(sym) => module.find_export(sym).ok_or(Error::ExportNotFound(recipe.name))?,
		Anchor::Signature(treatment, mask) => Signature::new(*treatment, mask).find(module, recipe.name)?,
		Anchor::From(dep) => resolved(dep).ok_or(Error::NotFound(recipe.name))?
	};

	for &nth in recipe.hops {
		addr = disasm::follow_call(module, addr, nth, recipe.name)?;
	}

	let value = match recipe.extract {
		Extract::Entry => Ok(addr),
		Extract::AbsMem(select) => disasm::abs_mem_operand(module, addr, select, recipe.name),
		Extract::RegMemDisp(select) => disasm::reg_mem_disp_operand(module, addr, select, recipe.name),
		Extract::RegMemDispAfterAbsMem { after, select } => {
			let after_abs_mem = resolved(after).ok_or(Error::NotFound(recipe.name))?;
			disasm::reg_mem_disp_after_abs_mem(module, addr, after_abs_mem, select, recipe.name)
		}
		Extract::Offset(delta) => Ok((addr as isize + delta) as usize)
	}?;
	Ok(ResolvedRecipe {
		value,
		extraction_address: addr
	})
}
