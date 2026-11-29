# Rust toolchains, formatting, and minimum Rust versions

`rust-toolchain.toml` names the build Rust version and both targets for local development. In CI,
`RUSTUP_TOOLCHAIN` is set to that same version instead of letting rustup follow
`rust-toolchain.toml`, which would also fetch the target a job does not build. Any Rust version
update must change `rust-toolchain.toml`, `RUST_VERSION`, and `RUSTUP_TOOLCHAIN` together, because
the `format` job checks that all three agree.

Formatting uses a pinned nightly toolchain (`RUSTFMT_TOOLCHAIN` in `ci.yml`) because `.rustfmt.toml`
relies on unstable rustfmt options. `dmasm/.rustfmt.toml` overrides the workspace configuration for
`dmasm/`, keeping rustfmt's defaults with edition 2018 to preserve the style dmasm used as a
separate repository.

The `clippy` job checks both targets because code under `cfg(unix)` or `cfg(windows)` is checked
only when compiling for that target. The Windows step runs even when the Linux step fails (provided
fetching the SDK succeeds), so a single run reports warnings from both targets.

`auxtools`, `auxtools-impl`, and `dmasm-bytecode` keep an older minimum Rust version than the rest
of the workspace, because external projects depend on them and should not be forced onto a recent
compiler. The `minimum-rust` job builds them with their declared version, so using a newer language
feature in any of those crates fails CI.

## Applies to

- `rust-toolchain.toml`
- `.rustfmt.toml`
- `dmasm/.rustfmt.toml`
- `.github/workflows/ci.yml`: `env` block, `format` job, `clippy` job, and `minimum-rust` job
- `Cargo.toml`: `rust-version` field
- `auxtools/Cargo.toml`: `rust-version` field
- `auxtools-impl/Cargo.toml`: `rust-version` field
- `dmasm/bytecode/Cargo.toml`: `rust-version` field
