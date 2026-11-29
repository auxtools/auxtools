# Publishing `auxtools` and `auxtools-impl` to crates.io

Only `auxtools` and `auxtools-impl` are published to crates.io. Every other workspace crate sets
`publish = false`, and installing the CLI from crates.io is not offered. Both crates share the
workspace version.

## Temporary copy of `byond-scan`

`auxtools` locates BYOND's internal functions with `byond-scan`
(https://github.com/Absolucy/byond-scan, licensed MPL-2.0). Because crates.io refuses Git
dependencies and `byond-scan` is not published there, its source lives temporarily in
`auxtools/src/byond_scan`, copied from revision `362cbe051c27aaa6d9a06f0aaa245db8c35ebd00`. Once
`byond-scan` is published on crates.io, `auxtools` will depend on it again and
`auxtools/src/byond_scan` will be deleted.

The copied module stays under MPL-2.0: `auxtools/src/byond_scan/LICENSE.md` holds its license, every
file in the module must start with the MPL-2.0 Exhibit A notice, and `auxtools/Cargo.toml` keeps
`license = "MIT AND MPL-2.0"` for as long as the copy remains. The copy follows the workspace's
formatting and lints and drops unused upstream code. It is marked `#[doc(hidden)]` so `debug_server`
and the `check_recipes` example can reach it without exposing it in the public API of `auxtools`.

The user instructions (`README.md`, `docs/rust-library.md`, `auxtools/README.md`, and the crate's
front page on docs.rs) tell users to set `[profile.dev.package.auxtools]` `opt-level = 3`, which
covers the scanner only while it is part of the `auxtools` crate. When `auxtools` depends on
`byond-scan` again, those instructions must change (or the scanner must be kept optimized some other
way), or a user's first initialization goes back to taking minutes.

## Versions, package contents, and docs.rs

Users do not depend on `auxtools-impl` directly: its procedural macros are re-exported by
`auxtools`, and their expansions name `auxtools::...` paths that work only through `auxtools`.

Both crates share the workspace version (`version.workspace = true`). `auxtools/Cargo.toml` pins
`auxtools-impl` to the exact same version (`=VERSION`) because macro expansions can reference
`auxtools` items that change between releases, and `ci/set-version.py` (`AUXTOOLS_TOML`) updates
that requirement alongside the workspace version so the two never drift.

Each crate's `Cargo.toml` uses `include` to limit the package to what the build needs.
`auxtools/LICENSE` and `auxtools-impl/LICENSE` are symbolic links to the repository's `LICENSE`,
because Cargo packages only files inside the crate's directory and follows symlinks when packing the
archive.

`[package.metadata.docs.rs]` in `auxtools/Cargo.toml` builds documentation for both 32-bit targets.
Because docs.rs runs build scripts, has no MSVC toolchain for the Windows target, and links no
native code during rustdoc builds, `auxtools/build.rs` skips compiling C++ and assembly whenever
`DOCS_RS` is set.

`cargo publish` verifies each package by compiling it. `auxtools` must be verified against
`i686-unknown-linux-gnu` because its build script assembles 32-bit code that cannot build for a
64-bit host.

## Applies to

- `auxtools/src/byond_scan`
- `auxtools/Cargo.toml`: `include`, `license`, `[package.metadata.docs.rs]`, `auxtools-impl` requirement
- `auxtools-impl/Cargo.toml`: `include`, `version`
- `auxtools/build.rs`: `DOCS_RS`
- `ci/set-version.py`: `AUXTOOLS_TOML`
