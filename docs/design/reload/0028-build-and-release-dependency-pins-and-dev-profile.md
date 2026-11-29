# Git dependencies and the dev build profile

`dreammaker` and `dap-types` come from auxtools' fork of SpacemanDMM, because dmasm's proc compiler
relies on parser fixes that are in the fork and not upstream. `byond-scan` is copied into `auxtools`
rather than declared as a pinned Git dependency.

`[profile.dev.package.auxtools]` builds `auxtools` at `opt-level = 3` in dev builds because
`auxtools` carries the `byond-scan` scanner and finds BYOND's functions by scanning BYOND's code
once per pattern. Unoptimized, resolving every pattern takes minutes (3 minutes 36 seconds on BYOND
516.1689, compared with 3.7 seconds at `opt-level = 3`).

## Applies to

- `Cargo.toml`: `[workspace.dependencies]`, `[profile.dev.package.auxtools]`
