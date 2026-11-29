# Proc names, references, and definition order

Which definition a proc reference reaches depends on DreamMaker's ordering of a type's definitions
for that proc, which differs from the parser's order. DreamMaker also rejects several reference
forms that the parser accepts.

## Runtime names and parameters

- A dynamic call finds a proc by its runtime name: `set name`, or otherwise the proc's name with
  underscores replaced by spaces.
- BYOND omits `...` and absolute-path parameters from a proc's parameter list, so the compiler
  gives them no argument slots.

## Definition order

- Definition order decides which override `type::name()` reaches. An override keeps its source
  position, while a declaration takes the position of the type's first declaration of the same kind
  (`proc` or `verb`). An override can therefore precede the declaration. SpacemanDMM always puts
  the declaration first, so dmasm reorders them.
- In `stddef.dm`, the `proc` blocks of the types in `STDDEF_PROC_BLOCKS` precede all user code,
  which affects the definition order DreamMaker sees for those types.

## Proc references

- DreamMaker requires `/type/proc/name` to name the declaring type and refuses it otherwise. dmasm
  compiles it and warns `ProcPathNotDeclared`.
- `.proc/name` searches ancestor types.
- `type::name()` resolves, on the nearest type that defines the proc, to that type's last
  definition in DreamMaker's order. The declaration is reached with `.proc/name` rather than
  `type::name()`, and a path names only the first override (see
  [resolving proc paths as DreamMaker does](../debug-server/0040-resolving-proc-paths-as-dreammaker-does.md)).
- DreamMaker never resolves `type::name()` to a verb's declaration and refuses `type::verb()` when
  there is no override. dmasm refuses it too.
- SpacemanDMM folds a `type::name()` default to the path of its target. When a default is exactly
  `type::name()` and the target is a later override, dmasm drops the folded value and refuses the
  initializer, because a path can name only the first override. Inside a larger expression, the
  folded path stays.

## Applies to

- `dmasm/compiler/src/compiler/procs.rs`: `call_var`, `compile_proc_as`, `STDDEF_PROC_BLOCKS`,
  `definition_order`, `definition_order_at`, `last_definition`, `type_proc_path`,
  `unfold_unsupported_proc_references`, proc path lookup
