# Matching static and const local variables across a reload

BYOND stores a proc's static and const local variables among the globals, under the same name as any
global variable of that name, so the running world cannot tell them apart on its own. The only
signal that separates them is the order of reads of that name in the proc's old bytecode, where each
read targets either one of the proc's locals of that name or the global.

A static variable's value lives in its slot. Giving an existing static a new slot during a reload
would lose its value, and sending a static the world already has would allocate a second slot and
run its initializer again. A static that no code reads is absent from the bytecode altogether.
Without the read lists described below, a reload that redeclares a global could overwrite a static
of the same name, or the other way around.

## Information sent to the world

The world uses these read lists to distinguish static and const locals from globals of the same
name, and remembers their slots as local slots even after the locals are renamed:

- **`LocalReads`:** Sent per variable name for each reloaded proc whose old or new code has static
  or const locals, reporting the old code's reads of that name. Each entry in `reads` holds either
  the local's number among the proc's locals of that name or `None` for a global. When dmasm cannot
  compile the old code, `reads` is empty and `parsed` lists the reads of that name from the parsed
  body instead. Each `ParsedRead` records the line range DreamMaker may assign to the read
  (`first_line` to `last_line`) and what it reads: `ReadOf::Local` with the local's number,
  `ReadOf::Global` when it may read a global or a type's variable of that name, or `ReadOf::Either`
  when the scan cannot tell.
- **`LocalReads::kept`:** The new code's locals of that name that keep the slot of an old local,
  encoded as pairs of the new local's number and the old local's number. The old code read each such
  slot as that local.
- **Removed procs:** For each removed proc that declares a static or const local, the old code's
  reads of the local's name. The world uses them to continue recognizing those slots as locals after
  the proc is gone.
- **Procs left as built:** For each proc whose statics are initialized by global init and that the
  reload leaves as built, the old code's reads. Each of their locals keeps its slot, and the world
  finds the statics' slots using these reads.
- **`ShadowingProc`:** Each proc that declares a static or const local sharing a name with a global
  redeclared by the plan, together with its old code's reads of that name, so the world can tell the
  local from the global.

## Which locals keep their slots

- A static the world already has keeps its slot and its value.
- A local of the new code corresponds to the old code's local at the same position among the blocks,
  and keeps that local's slot only when the old code read the slot as that local.
- A const that keeps its slot and is read by the new code is sent marked `constant`, so the world
  sets its slot to the value.
- The initializers of new statics that run once count as reads by the new code.
- A local that does not keep a slot is sent as a new static, except for a local of the old code that
  the new code does not read either (its initializer already ran when the world started, so it is
  not sent).
- An old static whose initializer runs at world start is not sent either, because the world finds
  its slot from where the initializer sets it.
- When dmasm cannot compile the old code, a static whose initializer does not run at world start is
  also sent with its initial value if it keeps a slot and is read by the new code. The world uses
  the old slot when it can identify that slot from the reads, and gives the static a new slot
  otherwise, so the reload proceeds either way.
- Locals that matching refuses (described below) receive new slots.

## Refusing ambiguous matches

A reload is refused when it leaves static or const locals of one name in blocks of the same kind
that cannot be matched one-to-one with the old code's locals, making it impossible to determine
which of them should keep their values. The refusal reads `"cannot match static or const local
variables with this name in blocks of the same kind (N now, M before), so auxtools cannot determine
which ones keep their values"`. The need for a rebuild is named only by the `"rebuild required"`
summary of the event that carries the refusals.

## Fallback reads from the parsed body

When read information comes from the parsed body instead of compiled bytecode, read order cannot be
compared against the old bytecode because dmasm did not produce that bytecode. Line numbers are
compared instead, to the extent that DreamMaker's line assignment can be predicted from the source.

DreamMaker marks a statement's code with the statement's first line, but a call that starts on a
later line of the statement, or an operator on a later line, can move the line forward for the rest
of the statement or for code before it. In both examples below, DreamMaker assigns every read in the
statement to its second line (both reads in the first example, and all three in the second):

```dm
return f(
    f(n, 0),
    global.n)
```

```dm
x = n + \
    f(0, global.n) + n
```

Each parsed read therefore records a range of lines from the first line of its statement, its
condition (`if`, `else if`, `while`, and `do ... while`), a `for` loop's header, or a `switch`
case's values, to the last line of any term in that expression. For a parameter default, the range
starts at the parameter's own line.

A bare name read before a static or const of that name is declared resolves to that variable when
the declaration is in the same block or an enclosing one (DreamMaker warns `var_before_def`). The
innermost block wins: a static declared later in the read's own block takes precedence even when a
static of that name is already declared in an enclosing block. Declarations in nested blocks that
have already ended or that come later do not count. Because DreamMaker marks such reads with line 0
in some places (`n++`, and a parameter default that is the bare name alone, as in `b = n`) and with
the statement or parameter line in others (`. = n`, `b = n + global.n`), the read counts on line 0
as well as on its own lines. A read is `ReadOf::Either` when two declarations of the name share the
line of the one it reads.

The world compares the parsed reads with the old bytecode's reads of that name. Each slot read on a
line is checked against every parsed read whose range includes that line:

- When every matching parsed read is of local `n`, the slot is local `n`'s slot.
- When every matching parsed read may be of a global or a type's variable, the slot is not one of
  the proc's locals.
- When the matching parsed reads have more than one kind, or any of them is `ReadOf::Either`, the
  line yields no information.

The world does not distinguish any of the slots if a slot is read on a line that no parsed read
covers, in another file, or as two different things, or if two locals would share a slot. In a
world built without debug information, all reads are treated as being on one line. Because the
ranges are wide, a multi-line statement that reads both a local and a global of the same name yields
no information about either.

A parameter with the same name as a local hides that local. A read of a local const still counts
even if DreamMaker folds it away. When that happens, the world finds no slot for it, and the const
receives a new slot when the new code reads it.

Changing the reload plan or these types changes the wire protocol (see
[protocol compatibility](0005-protocol-compatibility.md)).

## Applies to

- `auxtools-protocol/src/messages.rs`: `LocalReads`, `ParsedRead`, `ShadowingProc`,
  `HotReloadRequest`
- `auxtools-cli/src/reload.rs`: `unmatched_locals`, `shadowing_procs`, `without_existing_statics`,
  `removed_locals`, `owners_locals`
- `auxtools-cli/src/reload/reads.rs`: `parsed_reads`
- `debug_server/src/hot_reload.rs`: `ProcGlobals::told_apart_by_line`, `GlobalUses::lines_of`
