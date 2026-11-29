# Compiling `null` literals as variable reads

DreamMaker compiles a `null` literal as a read of the `null` variable (`GetVar null`) wherever a
variable is allowed, and emits `PushVal null` elsewhere. The two forms behave the same. To match
DreamMaker, dmasm represents `null` as `Variable::Null`.

When pointing to the first difference, the comparison tool's `first_difference` skips places where
dmasm has `PushVal null` and DreamMaker has `GetVar null`, though they still count as differences
when judging a match.

## Applies to

- `dmasm/compiler/src/compiler/term.rs`: the `Null` term
- `dmasm/compiler/examples/compare_dreammaker/compare.rs`: `first_difference`
