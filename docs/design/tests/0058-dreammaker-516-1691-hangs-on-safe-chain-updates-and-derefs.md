# DreamMaker 516.1691 hangs on safe-chain increments and dereferences

DreamMaker 516.1691 hangs during compilation on prefix or postfix `++` and `--` applied to a safe
chain (`?.`, `?:`, or `?[`) and on `*` applied directly to one (in reads, writes, `del`, and
`for ... in`). Earlier builds compile these forms normally.

To keep suites building on 516.1691 without losing coverage on other builds, `compare_dreammaker`
accepts comma-separated build ranges so single-build exclusions do not split or drop fixtures, and
the hot-reload host swaps hanging `++` statements for `+= 1` only in its DreamMaker-built reference
procs on 516.1691 so hot-reloaded procs still exercise dmasm on the original form.

## Applies to

- `dmasm/compiler/examples/compare_dreammaker/main.rs`: `builds_include`, `split_builds_spec`,
  `parse_builds`
- `tests/hot_reload_test_host/statics.dm`: `st_scoped_update_built`, `st_scoped_calls_built`
