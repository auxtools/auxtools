//! Resolves BYOND's internal functions and globals in the running process by
//! name.
//!
//! Each symbol has platform-specific recipes (byte patterns or exports) scoped
//! to ranges of BYOND builds. Lookups return `Result<usize, String>` with a
//! descriptive error naming the missing symbol rather than a null pointer.

pub mod builds;
mod linux;
mod windows;

use byond_scan::{resolve_recipe_with_trace, Module, Recipe, ResolvedRecipe};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
	Linux,
	Windows
}

impl Platform {
	pub const RUNNING: Platform = if cfg!(windows) { Platform::Windows } else { Platform::Linux };

	pub const fn recipes(self) -> &'static [Recipe] {
		match self {
			Platform::Linux => linux::RECIPES,
			Platform::Windows => windows::RECIPES
		}
	}
}

/// Returns `true` if the registry supports the given BYOND `version` and
/// `build`.
///
/// Accepts BYOND 515 from build 1637 and BYOND 516 from build 1648 with no
/// upper build limit (see `builds::SUPPORTED`). All other major versions return
/// `false`.
pub fn accepts(version: u32, build: u32) -> bool {
	builds::SUPPORTED.iter().any(|&(major, first)| major == version && build >= first)
}

/// Checks that the registry supports the given BYOND `version` and `build`.
///
/// Returns `Ok(())` when [`accepts`] returns `true` for the same arguments.
///
/// # Errors
///
/// Returns an error message naming the unsupported build and the supported
/// BYOND builds when [`accepts`] returns `false`.
pub fn check_supported(version: u32, build: u32) -> Result<(), String> {
	if accepts(version, build) {
		return Ok(());
	}
	let entries: Vec<String> = builds::SUPPORTED
		.iter()
		.map(|&(major, first)| format!("{major} from {major}.{first}"))
		.collect();
	let supported = match entries.split_last() {
		Some((last, [])) => last.clone(),
		Some((last, [only])) => format!("{only} and {last}"),
		Some((last, earlier)) => format!("{}, and {last}", earlier.join(", ")),
		None => String::new()
	};
	Err(format!("unsupported BYOND build {version}.{build}: auxtools supports BYOND {supported}"))
}

/// Returns the recipe for `name` on `platform` matching `build`.
///
/// If no recipe's range contains `build`, falls back to the newest recipe
/// preceding `build`, or the first recipe listed for `name` if all ranges start
/// after `build`. Returns `None` only when `platform` defines no recipes for
/// `name`. Does not verify that `build` is supported.
pub fn recipe_for(platform: Platform, name: &str, build: u32) -> Option<&'static Recipe> {
	let named = || platform.recipes().iter().filter(move |recipe| recipe.name == name);
	named()
		.find(|recipe| recipe.versions.contains(build))
		.or_else(|| {
			named()
				.filter(|recipe| recipe.versions.max < build)
				.max_by_key(|recipe| recipe.versions.max)
		})
		.or_else(|| named().next())
}

pub fn names(platform: Platform) -> Vec<&'static str> {
	let mut names = Vec::new();
	for recipe in platform.recipes() {
		if !names.contains(&recipe.name) {
			names.push(recipe.name);
		}
	}
	names
}

/// Returns `true` if `build` falls between the start of `name`'s earliest
/// recipe and the end of its latest recipe on `platform`.
///
/// Returns `false` if `platform` has no recipe for `name`.
pub fn needed(platform: Platform, name: &str, build: u32) -> bool {
	let named = || platform.recipes().iter().filter(move |recipe| recipe.name == name);
	named().any(|recipe| recipe.versions.min <= build) && named().any(|recipe| build <= recipe.versions.max)
}

pub fn resolve(module: &Module, platform: Platform, (version, build): (u32, u32), name: &str) -> Result<usize, String> {
	resolve_traced(module, platform, (version, build), name).map(|found| found.value)
}

pub(crate) fn resolve_traced(module: &Module, platform: Platform, (version, build): (u32, u32), name: &str) -> Result<ResolvedRecipe, String> {
	let recipe = recipe_for(platform, name, build).ok_or_else(|| format!("could not find {name} (no such pattern)"))?;
	resolve_checked(module, platform, (version, build), recipe)
}

pub fn resolve_with_trace(module: &Module, platform: Platform, (version, build): (u32, u32), recipe: &Recipe) -> Result<ResolvedRecipe, String> {
	if recipe.name == "appearance_tree_unlink_tail" {
		return resolve_appearance_unlink_tail(module, platform, (version, build));
	}
	if platform == Platform::Linux {
		if let Some(custom) = linux::resolve_custom(module, recipe, |dep| resolve(module, platform, (version, build), dep)) {
			return custom;
		}
	}
	let earlier = |name: &str| resolve(module, platform, (version, build), name).ok();
	resolve_recipe_with_trace(module, recipe, earlier).map_err(|err| err.to_string())
}

pub(super) fn module_slice(module: &Module, address: usize, len: usize) -> Option<&[u8]> {
	let offset = address.checked_sub(module.range_start())?;
	let end = offset.checked_add(len)?;
	module.range().get(offset..end)
}

pub(super) fn branch_target(module: &Module, opcode_at: usize, opcode_len: usize) -> Option<usize> {
	let disp_at = opcode_at.checked_add(opcode_len)?;
	let next = disp_at.checked_add(4)?;
	let bytes: [u8; 4] = module_slice(module, disp_at, 4)?.try_into().ok()?;
	let rel = i32::from_le_bytes(bytes);
	let target = next.checked_add_signed(rel as isize)?;
	module.is_executable(target).then_some(target)
}

fn resolve_appearance_unlink_tail(module: &Module, platform: Platform, version: (u32, u32)) -> Result<ResolvedRecipe, String> {
	let unlink = resolve(module, platform, version, "appearance_tree_unlink")?;
	let je_offset = match platform {
		Platform::Windows => 12,
		Platform::Linux if version.1 < builds::LINUX_FRAMELESS => 14,
		Platform::Linux => 17
	};
	let je_addr = unlink
		.checked_add(je_offset)
		.ok_or_else(|| "appearance_tree_unlink_tail branch address overflow".to_owned())?;
	if module_slice(module, je_addr, 2) != Some(&[0x0F, 0x84]) {
		return Err("appearance_tree_unlink does not branch to its threaded-list tail where expected".to_owned());
	}
	let tail = branch_target(module, je_addr, 2).ok_or_else(|| "appearance_tree_unlink_tail target is invalid".to_owned())?;
	let distance = tail
		.checked_sub(unlink)
		.ok_or_else(|| "appearance_tree_unlink_tail precedes appearance_tree_unlink".to_owned())?;
	if distance > 0x400 {
		return Err("appearance_tree_unlink_tail target is outside appearance_tree_unlink".to_owned());
	}
	Ok(ResolvedRecipe {
		value: tail,
		extraction_address: je_addr
	})
}

fn resolve_checked(module: &Module, platform: Platform, (version, build): (u32, u32), recipe: &Recipe) -> Result<ResolvedRecipe, String> {
	let name = recipe.name;

	check_supported(version, build)?;
	if build < recipe.versions.min {
		let first = platform
			.recipes()
			.iter()
			.filter(|other| other.name == name)
			.map(|other| other.versions.min)
			.min();
		return Err(format!(
			"could not find {name} (available from build {}, not on BYOND build {version}.{build})",
			first.unwrap_or(recipe.versions.min)
		));
	}

	resolve_with_trace(module, platform, (version, build), recipe).map_err(|err| format!("could not find {name} ({err})"))
}

fn module_and_build() -> Result<(Module, (u32, u32)), String> {
	let module = Module::current().map_err(|err| format!("could not locate BYOND core ({err})"))?;
	let build = byond_scan::version().map_err(|err| format!("could not read the BYOND version ({err})"))?;
	Ok((module, build))
}

/// Resolves the address of `name` in the running BYOND process using the recipe
/// for the current build.
///
/// Prefer [`find!`](crate::internals::registry::find) when `name` is a string
/// literal to validate it at compile time.
///
/// # Errors
///
/// Returns an error if BYOND's core library or version cannot be read, if
/// `name` has no recipe on this platform, if the running build is unsupported
/// or older than the recipe, or if the pattern cannot be found.
pub fn address(name: &str) -> Result<usize, String> {
	let (module, build) = module_and_build()?;
	resolve(&module, Platform::RUNNING, build, name)
}

pub const fn defines(name: &str) -> bool {
	byond_scan::defines(Platform::RUNNING.recipes(), name)
}

macro_rules! find {
	($name:literal) => {{
		const _: () = assert!($crate::registry::defines($name), concat!("the registry has no recipe called ", $name));
		$crate::registry::address($name)
	}};
}
pub(crate) use find;

/// Resolves a BYOND symbol by string literal name, returning
/// `Result<usize, String>` like `address`.
///
/// Validates at compile time that the target platform defines a recipe for the
/// given name, producing a compile error if it is missing.
#[cfg(feature = "internals")]
#[doc(hidden)]
#[macro_export]
macro_rules! __registry_find {
	($name:literal) => {{
		const _: () = assert!(
			$crate::internals::registry::defines($name),
			concat!("the registry has no recipe called ", $name)
		);
		$crate::internals::registry::address($name)
	}};
}

pub(crate) fn byond_build() -> Result<u32, String> {
	Ok(module_and_build()?.1 .1)
}

pub(crate) fn current_module_and_version() -> Result<(Module, (u32, u32)), String> {
	module_and_build()
}

#[cfg(test)]
mod tests {
	use super::*;

	const PLATFORMS: [Platform; 2] = [Platform::Linux, Platform::Windows];

	#[test]
	fn a_name_has_one_recipe_a_build() {
		for platform in PLATFORMS {
			let recipes = platform.recipes();
			for (index, recipe) in recipes.iter().enumerate() {
				assert!(
					recipe.versions.min <= recipe.versions.max,
					"{platform:?} {} has an empty range",
					recipe.name
				);
				for other in &recipes[index + 1..] {
					let apart = recipe.versions.max < other.versions.min || other.versions.max < recipe.versions.min;
					assert!(
						recipe.name != other.name || apart,
						"{platform:?} has two recipes for {} on some build: {:?} and {:?}",
						recipe.name,
						recipe.versions,
						other.versions
					);
				}
			}
		}
	}

	#[test]
	fn a_names_newest_recipe_has_no_last_build() {
		const ENDED: [(Platform, &str); 1] = [(Platform::Linux, "misc_intern")];
		for platform in PLATFORMS {
			for recipe in platform.recipes() {
				let newest = platform
					.recipes()
					.iter()
					.filter(|other| other.name == recipe.name)
					.map(|other| other.versions.max)
					.max();
				assert!(
					newest == Some(u32::MAX) || ENDED.contains(&(platform, recipe.name)),
					"{platform:?} {} ends at {newest:?}",
					recipe.name
				);
			}
		}
	}

	#[test]
	fn a_name_is_needed_from_its_first_build_to_its_last() {
		let needed = |name, build| needed(Platform::Linux, name, build);
		assert!(!needed("alist_table_count", builds::FIRST_516 - 1) && needed("alist_table_count", 5000));
		assert!(needed("misc_intern", 1643) && !needed("misc_intern", 1644));
		assert!(!needed("register_typepath", 1640) && needed("register_typepath", 1641));
		assert!(needed("appearance_send", 1645));
		assert!(!names(Platform::Windows).contains(&"misc_intern") && names(Platform::Linux).contains(&"misc_intern"));
	}

	#[test]
	fn a_lookup_takes_the_recipe_for_the_build() {
		let range = |name, build| {
			let versions = recipe_for(Platform::Linux, name, build).unwrap().versions;
			(versions.min, versions.max)
		};
		assert_eq!(range("get_variable", 1637), (1637, 1643));
		assert_eq!(range("get_variable", 1644), (1644, 1647));
		assert_eq!(range("get_variable", 1648), (1648, u32::MAX));
		assert_eq!(range("get_variable", 5000), (1648, u32::MAX));
		assert_eq!(
			range("get_variable", 1500),
			(1648, u32::MAX),
			"a build older than every range gets the first recipe, which refuses it"
		);
		assert_eq!(range("appearance_send", 1643), (1637, 1643));
		assert_eq!(range("appearance_send", 1645), (1644, u32::MAX));
		assert_eq!(
			range("misc_intern", 1700),
			(1637, 1643),
			"a build past a name's last range gets that last recipe"
		);
		assert!(recipe_for(Platform::Linux, "no_such_name", 1648).is_none());
	}

	#[test]
	fn an_unsupported_build_is_refused_before_any_lookup() {
		let module = Module::from_parts(0, 0x1000, &[0x90]);
		let unsupported = "unsupported BYOND build 514.1589: auxtools supports BYOND 515 from 515.1637 and 516 from 516.1648";
		assert_eq!(check_supported(514, 1589).unwrap_err(), unsupported);
		for (platform, version) in [
			(Platform::Linux, (514, 1589)),
			(Platform::Windows, (515, 1636)),
			(Platform::Linux, (515, 1636)),
			(Platform::Windows, (516, 1640)),
			(Platform::Linux, (517, 1700))
		] {
			let refused = resolve(&module, platform, version, "current_execution_context").unwrap_err();
			assert_eq!(refused, check_supported(version.0, version.1).unwrap_err());
		}
		assert!(check_supported(515, 1637).is_ok() && check_supported(516, 1648).is_ok());
		assert!(check_supported(516, builds::NEWEST_CHECKED + 100).is_ok());
	}

	#[test]
	fn a_supported_build_reports_the_name_it_could_not_find() {
		let module = Module::from_parts(0, 0x1000, &[0x90]);
		assert_eq!(
			resolve(&module, Platform::Linux, (515, 1637), "register_typepath").unwrap_err(),
			"could not find register_typepath (available from build 1641, not on BYOND build 515.1637)"
		);
		assert_eq!(
			resolve(&module, Platform::Linux, (516, 1689), "get_variable").unwrap_err(),
			"could not find get_variable (no match for: get_variable)"
		);
	}
}
