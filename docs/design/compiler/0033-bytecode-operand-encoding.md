# Bytecode operand encoding and decoding

A field name in BYOND bytecode is a string ID in the same operand slot as access modifiers such as
`usr`, `src`, and `callee` (`0xFFCD..=0xFFF1`, checked by `is_access_modifier`). DreamMaker sets
`STRING_NOT_MODIFIER_BIT` on field string IDs in that range so BYOND does not read an access
modifier instead, and never sets it anywhere else, not even on `dynamic_proc` names whose string ID
falls in the range. The assembler therefore sets the bit only on colliding field string IDs, and the
disassembler clears it only on a field string ID in that range and rejects it on any other operand
or out-of-range ID. As a known limit, DreamMaker 515 stops the range at `0xFFEF` rather than
`0xFFF1` (#295).

## `in` operands

- The coordinate form of `x in block(...)` always takes six coordinates, and DreamMaker pads
  missing coordinates with `PushVal null`.
- DreamMaker emits the step form for `x in a to b step c`, even though DreamDaemon always returns
  false for it and leaves an extra value on the stack. The bytecode crate models this form only to
  read and write DreamMaker's output.

## Prefab values, datum types, and `reads_caller`

- Prefab initializer variables are assembled in order of their name's string ID. That order must be
  fixed and match the stored initializer because assembled prefab code is matched by exact code
  against existing instances (`get_instance`).
- The disassembler keeps a datum type value (tag `0x20`) as raw tag and data rather than a path so
  consumers can rebuild the exact type reference. Using `value_to_string_data` would lose it and
  fails for types the environment cannot name.
- `reads_caller` checks whether a proc reads `caller` or `callee` by decoding operands rather than
  scanning raw words, because `0xFFF0` (`caller`) can also be a proc ID, a type ID, or half of a
  float.

## Applies to

- `dmasm/bytecode/src/access_modifiers.rs`: `STRING_NOT_MODIFIER_BIT`, `is_access_modifier`
- `dmasm/bytecode/src/operands.rs`: `DMString::disassemble_field`, the `Field` case of `Variable`'s
  assembly, `IsInParams`, `Value::Prefab`, and the `0x20` case of `Value`'s disassembly
- `dmasm/bytecode/src/bytecode.rs`: `reads_caller`
- `dmasm/bytecode/src/assembler.rs`: `get_instance`
