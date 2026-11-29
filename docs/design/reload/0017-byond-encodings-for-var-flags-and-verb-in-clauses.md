# BYOND encodings for variable flags and verb `in` clauses

Because the world applies a reload plan using BYOND's own values, the plan stores variable
declaration flags and built-in verb `in` clauses in BYOND's encodings.

## Variable flags

BYOND encodes a declared variable's kind as flag bits: `1` for `static` or `global`, `2` for
`const`, and `4` for `tmp`.

`NewVar::flags` and `Redeclared::flags` carry these bits directly. A `const` always receives bit `1`
as well, producing `3`, and a global variable always receives bit `1`.

## Verb `in` clauses

BYOND encodes a verb argument's built-in `in` clause as a single word. The low byte identifies the
kind:

| Kind      | Value |
|-----------|-------|
| `view`    | 1     |
| `oview`   | 2     |
| `usr.loc` | 3     |
| `range`   | 5     |
| `orange`  | 6     |
| `usr`     | 8     |
| `world`   | 0x10  |

The byte above holds the range: `0x7D` when no range is specified, and `0x7F` for kinds that take no
range. An argument with no `in` clause is encoded as `0x7D01`. When an argument's `in` list is
compiled into a proc, the kind byte is `0x40` and the bits above it hold the proc's index in BYOND's
`in` list table (`(index << 8) | 0x40`) instead of a range.

`input()` uses the same kind and range values as separate operands of the `Input` and `InputColor`
instructions rather than packing them into one word, using kind `0x40` (`64`) for a list on the
stack and `0` when no list is given. Its `range` operand is `0` with source `0` or `0x40`, except
that the compiler emits `0x7D` (`125`) with source `0x40` when the list is a one-argument `view`,
`oview`, `range`, or `orange` call that is not a built-in source and is evaluated onto the stack.

`InList::Builtin` carries this encoded word. Both `usr` and `usr.contents` encode as kind `8`. The
`view`, `oview`, `range`, and `orange` clauses take an optional integer range below `0x7D` and may
also name `usr`. Any other clause is not built in and is represented either as `InList::Kept`
(retaining the running world's list) or as `InList::New` with compiled code when the list changed.

`set src` uses the same word. `set src = usr` encodes as kind `0x20` (`ChoiceSource::UsrSelf`) and
`set src = usr.loc` as kind `0x03`, both with range byte `0xFF` (`InClause::SETTING_UNRANGED`). A
proc with no `set src` holds range byte `0xFF` with kind `0` in those two bytes of its settings
word. `verb_src` and `ProcSettings::packed` encode these using `ChoiceSource` and `InClause`.

## Applies to

- `dmasm/bytecode/src/encodings.rs`: `var_flags`, `ChoiceSource`, `InClause`
- `dmasm/reload/src/reload.rs`: `NewVar`, `Redeclared`, `byond_flags`, `InList`, `builtin_in_list`,
  `verb_src`, `ProcSettings::packed`
- `dmasm/compiler/src/compiler/term.rs`: `emit_input`, `input_source`
- `debug_server/src/hot_reload.rs`: `declared_global`, `prepare_new_var`, `prepare_redeclared`,
  `in_list_proc`
