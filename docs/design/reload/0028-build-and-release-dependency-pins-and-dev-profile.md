# Dependency pins and the dev build profile

`dreammaker` and `dap-types` come from auxtools' fork of SpacemanDMM, because dmasm's proc compiler
relies on parser fixes that are in the fork and not upstream. `byond-scan` is pinned to a tested Git
revision directly in `Cargo.toml`, because projects depending on auxtools do not use its
`Cargo.lock` and receive only pins declared in the manifest.

`[profile.dev.package.byond-scan]` builds `byond-scan` optimized in dev builds, because auxtools
finds BYOND's functions by scanning BYOND's code once per pattern, which takes tens of seconds at
the start of every debugged world when unoptimized.

## Applies to

- `Cargo.toml`: `[workspace.dependencies]`, `[profile.dev.package.byond-scan]`
