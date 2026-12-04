# BYOND build quirks handled in tests

The test suite adjusts its expectations, checks, and test worlds for BYOND behavior changes and
build bugs that affect specific builds.

## `filters` is a list only from 516.1652

On Linux and Windows, `islist(M.filters)` for a mob `M` returns `0` on BYOND 515.1647 and
516.1648–516.1651, and `1` from 516.1652 onward. Its text representation is `mob.filters` on every
build checked, and `length()` is `0` for an empty filter list.

Because auxtools classifies a value as a list using BYOND's own `islist` function (see
[how list checks call the function behind `islist`](../auxtools/0019-list-checks-call-the-function-behind-islist.md)),
a `filters` value renders as its text on 516.1648–516.1651 (for example, `player.filters` for a
`/mob/player`) and as a list from 516.1652. Both match BYOND, so the variables test checks the
running build before choosing which representation to expect.

## `in` on a `vars` list is always false on Windows 516.1660

On Windows (`dd.exe`) 516.1660 only, `"name" in D.vars` and `"name" in global.vars` evaluate to `0`
for every variable, including variables compiled into the world. Linux 516.1660, Windows 516.1659,
and Windows 516.1661 all return `1`.

`D.vars.Find("name")` and `Find` on `global.vars` still return the variable's index. DreamMaker
rejects `global.vars.Find(...)` with `undefined proc` because `global.vars` has no declared list
type, so calling `Find` on `global.vars` requires binding it to a local declared
`var/list/globals`. The hot reload tests run `Find` checks on every build (and `tallies()` uses
`Find`), while keeping the `in` checks (including `tally_listed_by_in()`) everywhere except Windows
516.1660.

## Applies to

- `tests/dap_test/src/groups/variables.rs`: `FIRST_BUILD_WITH_FILTERS_AS_LIST`
- `tests/hot_reload_test/src/main.rs`: `in_finds_vars`, `WINDOWS_BUILD_WHERE_IN_MISSES_VARS`
- `tests/hot_reload_test_host/main.dm`: `tallies`, `tally_listed_by_in`
