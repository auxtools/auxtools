# Checking for known BYOND bugs

`auxtools check` compiles every proc in a DM project with `dmasm-compiler` and reports known BYOND
compiler and runtime bugs affecting the target build. It writes no `.dmb` and does not require BYOND
to be installed, making it straightforward to run in CI (see [README.md](../README.md) for
installation).

## Usage

```sh
auxtools check world.dme -DCIBUILDING --byond-version 516.1692
```

If `DME` is omitted, `auxtools check` uses the sole `.dme` in the current directory. Pass the
project's build defines with `-D` and the target BYOND build with `--byond-version` (defaults to
`516.1692`).

## What it checks

Examples of issues `auxtools check` catches include:

- Discarded return values in `operator<<=` and `operator>>=` before `516.1690`
- Discarded return values in `operator~=` and `operator~!` on `516.1674–516.1688`
- `operator**` calling `operator*`
- Ignored return values from `area/Uncross()` starting in `516.1683`
- `continue LABEL` and nested-loop `try` crashes before `516.1690`
- `continue LABEL` rejected for `for` loops on `516.1690`, for all `while` loops on
  `516.1690–516.1691`, and from `516.1692` onward for `while` loops whose body is not a single `for`
  loop
- `||=` and `&&=` receiver bugs on multi-field `?.` chains before `516.1691`, direct `?.` engine
  built-in variables on `516.1673–516.1691`, same-receiver plain chains on `516.1691`, and cached
  engine built-in variables from `516.1692`
- Safe-chain receiver bugs on calls before `516.1691` and on direct `*` dereference assignments
  (`*a?.p = b.x`) from `516.1692`
- Safe-chain `++`, `--`, and direct `*` dereferences that hang DreamMaker `516.1691` during
  compilation
- Wrong results or runtime errors when using the result of `+=`, `:=`, or other arithmetic/bitwise
  compound assignments on nested fields reached through a list element, call result, or `?.` chain
  (such as `return (a.items[1].child.x += 7)`, while standalone statements are unaffected)
- `pick()` ending in a zero weight before `516.1689`

See the [proc compiler reference](dmasm-compiler.md#warnings) for the full list.

## Output and exit codes

Text output prints each finding as `FILE:LINE: PROC: diagnostic`. `--json` emits
`{byond, procs, found, not_checked, parse_errors}`, where each entry in `found` carries a stable
diagnostic `id`.

Exit code `0` means no bugs were found, `5` means one or more bugs were found, and `1` means the
project could not be read. Parse errors and procs that dmasm cannot compile are listed as unchecked
on `stderr` (and in JSON) without changing the exit code.
