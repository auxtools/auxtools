# BYOND build quirks handled in tests

The test suite adjusts its expectations for BYOND behavior that differs across supported builds.

## `filters` is a list only from 516.1652

On Linux and Windows, `islist(M.filters)` for a mob `M` returns `0` on BYOND 515.1647 and
516.1648–516.1651, and `1` from 516.1652 onward. Its text representation is `mob.filters` on every
build checked, and `length()` is `0` for an empty filter list.

Because auxtools classifies a value as a list using BYOND's own `islist` function (see
[how list checks call the function behind `islist`](../auxtools/0019-list-checks-call-the-function-behind-islist.md)),
a `filters` value renders as its text on 516.1648–516.1651 (for example, `player.filters` for a
`/mob/player`) and as a list from 516.1652. Both match BYOND, so the variables test checks the
running build before choosing which representation to expect.

## Applies to

- `tests/dap_test/src/groups/variables.rs`: `FIRST_BUILD_WITH_FILTERS_AS_LIST`
