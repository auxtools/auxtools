// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! finds BYOND functions and globals inside a loaded `byondcore.dll` or
//! `libbyond.so`.
//!
//! BYOND's globals start out as zeros, so there's nothing to match on. they
//! get found through the instructions that use them instead. anything read
//! out of a live instruction is already a real address on both platforms -
//! only an offset you pinned by hand needs `module.base() + offset`.
//!
//! there are no recipes in here, just the scanner. `README.md` covers how a
//! recipe works and how to write one.

mod decode;
pub mod disasm;
pub mod error;
pub mod module;
mod platform;
pub mod recipe;
pub mod signature;
pub mod validation;
pub mod version;

pub use disasm::{OperandSelect, RegMemDispSelect, Register};
pub use error::{Error, Result};
pub use module::{AddressRange, Module, MODULE_NAME};
/// looks up a BYOND export by name. for the handful of functions that are
/// exported and so need no byte pattern at all - byondapi's are.
pub use platform::find_export;
pub use recipe::{
	defines, names_contain, resolve_recipe, resolve_recipe_with_trace, Anchor, Extract, Recipe, RecipeApplicability, ResolvedRecipe, VersionRange
};
pub use signature::{parse_mask, Signature, SignatureTreatment};
pub use version::version;
