# Refusing undefined variables and fields

In proc code (hot reload, `auxtools check`, and comparisons with DreamMaker), dmasm refuses
undefined bare names and undefined fields with `CompileError::UndefinedVar`, matching the checks in
DreamMaker 515.1637 and 516.1689. Debugger expressions (`Compiler::debugger`) skip all of these
checks because they resolve names and fields against the running world at runtime, where a bare name
can still reach a parameter, a `src` variable, a static of the paused proc, or a global, and fields
are read by name.

## Bare names

DreamMaker refuses a type's `var/static` or `var/global` when named bare from a global proc or from
a proc of an unrelated type, and it refuses an object variable such as `type` named bare in a global
proc. dmasm applies the same rule, accepting a bare name only when it is a local, an argument, a
static of the proc, a variable on `src`'s type or its parents, or a root-level variable (a code
global or a built-in such as `vars` or `NORTH`).

## Later static and const locals

DreamMaker allows a proc to reference a `static` or `const` local declared later in the same `var`
statement (such as `var/A = S, static/S = 2`), the same block, or an enclosing block, including in
static initializers (see
[matching `static` and `const` locals by enclosing blocks](../reload/0016-static-and-const-locals-are-matched-by-their-blocks.md)),
and parameter defaults see the proc body's top-level later locals too. DreamMaker refuses a
declaration inside a nested block (such as an `if` block) when referenced outside it, including from
a parameter default. dmasm tracks these declarations per block and by declarator position in
`emit_block_inner` (`procs::LaterStatics`), makes the body's top-level later locals visible while
compiling parameter defaults, and resolves them from the innermost block outward
(`procs::later_static`), matching hot reload's `locals::later_at`. A visible later local hides a
variable of `src`'s type and a global of the same name, matching DreamMaker (which emits a
`var_before_def` warning and binds the name to the static's global slot, even when `src`'s variable
is a built-in `const` such as `/turf`'s `loc`). dmasm compiles references to a later local as global
slot accesses (see
[reading static and const variables from global slots](0004-statics-and-consts-are-read-from-global-slots.md))
and gives the later local its declared type (`procs::term_type` via `procs::later_static`, and
`locals::later_at` for static initializers).

DreamMaker skips undefined-field and built-in constant checks on the `.` and `:` steps of a chain
starting from a later `static` or `const` local (including in static initializers) until a list
index or a call ends the skip. When a chain starts at a bare name that resolves to a later local,
`procs::is_later_static` lets `emit_after` skip undefined-field checks (`procs::check_field`) and
`Compiler::writable_field` skip built-in constant checks (via `ChainBuilder::base`) on those `.` and
`:` steps. Other receivers in the same statement and steps after `[...]` or `()` remain checked.

- **`?.` and `del`:** Because a later local carries its declared type, `?.` constant checks and
  `del` write-back see that type (refusing writes such as `S?.view = 1` before `var/static/world/S`
  or `S?.loc = null` before `var/static/turf/S`, and omitting `del` write-back on `del S.loc` before
  `var/static/turf/S`). Undefined-field checks on `?.` after an untyped later local (such as
  `S?.loc = null` before `var/static/S`) remain accepted under the `?.` all-types leniency below.
- **Taking a pointer with `&`:** On a later local's chain, DreamMaker skips constant checks and
  checks only that the field the pointer lands on can be resolved (`& pointer operator cannot be
  used on a non-modifiable value`). dmasm skips constant checks and keeps undefined-field checks
  only when the chain under `&` consists of fields alone (`is_field_chain`), reporting
  `undefined variable`. Once a list index or call appears (such as `&S.nope[1]` or `&S.nope[1].x`),
  dmasm skips the check like other writes.

When a chain starts at a later `static` or `const` local declared without a type and its first step
is `.` (a field access or a proc call), DreamMaker 515.1637 and 516.1689 emit malformed bytecode:

- Plain writes (`S.x = 5`) emit `SetVar` with an empty field, no trailing operand, and no `End`.
  `S.x++` emits `Inc` with an empty field.
- Returning a field (`return S.x`, `return K.x`) emits only `End`, and reading a field into an
  assignment (`D.x = S.x`) emits `PushVal null`.
- Calling a proc (`S.f()`, `return S.f()`) emits `CallPath 0` with no object.

In DreamDaemon 516.1689, such reads return `null`, writes raise `Cannot modify null..`, and
`return S.f()` crashes the server. Chains using `:`, or starting from a typed later local and naming
a declared field (`S.x = 1`), build normally and match dmasm. On a typed later local, an undefined
field write such as `S.nope = 1` still compiles to malformed bytecode in DreamMaker (`PushInt 1`
and `SetVar` with an empty field and no `End`), while dmasm writes `nope` on the static without
warning. Because DreamMaker still builds untyped `.` chains, dmasm accepts them, compiles working
reads, writes, and calls on the local, and emits an `Id::ByondUntypedLaterStatic` warning
(`starts_untyped_later_dot_chain`, `untyped_later_dot_chain`).

DreamMaker refuses two forms when the target is a chain of fields alone (no index, call, or `*`)
whose first step is `.` right after an untyped later local (`untyped_later_field_chain`), and dmasm
refuses both with `CompileError::UntypedLaterStaticRefused`:

- Plain `=` used as a value (such as `D.x = (S.x = 1)` or `D.x = (S.n.x = 1)`), which DreamMaker
  rejects with a line-less `error: invalid variable`. Indexed targets (such as `D.x = (S.l[1] = 1)`
  or `D.x = (S.l[1].x = 1)`), dereferenced targets (`return (*S.x = 1)` from 516.1668), compound
  assignments, `++`, `:=`, `||=`, `:`, and typed later locals still build in both.
- Dereferencing with `*` (`*S.x`, `*S.n.x`, `*(S.x) = 1`) before BYOND build 516.1668, which fails
  in DreamMaker with `bad variable` on builds 515.1637–516.1667 and builds from 516.1668 onward
  (`ByondVersion::derefs_untyped_later_static`). Indexed chains such as `*S.l[1] = 1` and
  `*S.l[1].x` still build in both on those earlier builds.

## Field checks

How DreamMaker checks a `.` or `?.` field depends on whether the receiver is a declared variable or
a computed value (dmasm applies the per-type check below to `.`, while checking `?.` only against
all types):

- **Declared variables and typed calls.** For a declared variable (a local, argument, static,
  global, `src`, `usr`, `world`, `args`, `callee`, `caller`, `global.NAME`, or a field found on a
  declared type) or a call to a proc with an `as /type` return type, the receiver's declared type
  (or one of its parents) must declare the field. An untyped variable allows no `.` field at all:
  with `var/u`, DreamMaker refuses `u.type`, `u.x`, and `u.nonexistent = 1`. It also refuses
  `global.vars.len` and `global.vars.nonexistent` because `global.vars` has no declared type, while
  building `global.vars:len` and `L.len` after `var/list/L = global.vars`. These checks rely on
  typing `args` and array declarations (`var/L[5]`, where DreamMaker builds `L.len`) as `/list`,
  and `callee` and `caller` as `/callee`.
- **Other receivers.** For a built-in proc call, a call to a proc without a return type, `new`, a
  parenthesized operator expression, a text literal, `.`, a list element, or a field found by
  untyped search, dmasm refuses a `.` field only when no type declares that name. DreamMaker builds
  `(o || p).zz`, `new /obj().zz` (with `zz` declared only on `/datum/w`), `"abc".len`, and
  `(.).name`, and refuses `.nonexistent` on each.
- **Colon access (`:` and `?:`).** A field is refused only when no type declares its name. With
  `var/u`, both DreamMaker and dmasm refuse `u:nonexistent` while building `u:x` (for `x` declared
  on some type) and `u:type`.

Field errors include the access operator in the reported name (`.nonexistent` or `:nonexistent`),
with `?.` reported as `.`.

## Untyped searches and untyped built-ins

Two cases require treating a resolved field as an untyped value so a following `.` is refused only
when no type declares the name:

- **Fields found by untyped search.** After a call to a proc without a return type, a list index, a
  `:`, or a computed value, dmasm resolves a field to the last declaration in DreamMaker's visiting
  order (see [chain lookup of variables and procs](0006-chain-lookup-of-vars-and-procs.md)).
  DreamMaker does follow the type of a declaration it finds for that field, but dmasm cannot tell
  which declaration DreamMaker picks. For example, with `tmpw` declared only as
  `/datum/w/var/tmp/datum/w/tmpw` and `zz` only on `/obj/thing`, DreamMaker refuses `u:tmpw.zz` and
  `L[1].tmpw.zz` while building `u:tmpw.x`, and it refuses `u:next.x` and `u:a.b` where a built-in
  type also declares an untyped `next` or `a`. At the same time, DreamMaker builds `i.f().a.b` when
  `f()` has no return type and `/datum/item` declares `var/datum/item/a` and `var/datum/item/b`
  (even though dmasm's search for `a` ends at built-in `/matrix`'s untyped `a`), and it builds
  `daynight_controllers[AMBIENT_LIGHT_SRC_EARTH]?.light.color`. Because dmasm cannot reliably
  identify DreamMaker's chosen declaration, it treats the matched field as untyped to avoid false
  errors on the rest of the chain.
- **Built-in variables untyped in SpacemanDMM.** DreamMaker gives types to several built-in
  variables that SpacemanDMM's built-ins leave untyped, allowing `a.appearance.loc` (on an `/atom`),
  `callee.proc.name`, `callee.args.len`, `callee.usr.ckey`, `world.params.len`, and `a.verbs.len`
  (on an `/image`). dmasm therefore treats any untyped built-in variable as a computed value, both
  through `.` and when named bare in a type's proc (such as `appearance.loc` in an `/atom` proc).
  `global.vars` is the one exception: it remains an untyped declared variable so `global.vars.len`
  is refused, matching DreamMaker.

## Deliberate leniencies

dmasm accepts several forms that DreamMaker refuses because matching them would require DreamMaker's
exact type rules, and a wrong guess would reject valid code:

- `:` on a typed receiver whose type and subtypes lack the field, when another type declares it
  (`a:zz` where `a` is `/datum/w` and `zz` exists only on `/obj`)
- `?.` checked only against all types rather than the receiver's declared type (`u?.name` on an
  untyped `u`, and `a?.zz` or `a?.next?.zz = 3` on a typed `a` when `zz` is declared only on another
  type)
- `.` on parenthesized variables or fields (`(u).name`, `(x).zz`, `(next).zz`, `(a.next).zz`)
- `.` on the result of a built-in proc or `astype()`, which DreamMaker checks against the result
  type (`get_step(usr, 1).zz`, `astype(u, /datum/w).zz`)
- `.` after a field reached by `:` or a list index (`u:next.x`, `u:tmpw.zz`, `L[1].tmpw.zz`)

## Applies to

- `dmasm/compiler/src/compiler/procs.rs`: `find_var`, `LaterStatics`,
  `later_static`, `is_later_static`, `starts_untyped_later_dot_chain`, `untyped_later_dot_chain`,
  `untyped_later_field_chain`, `is_field_chain`, `term_type`, `names_variable`, `check_field`,
  `declared_on`, `names_declared`
- `dmasm/compiler/src/compiler.rs`: `emit_find_var`, `Compiler::writable_field`
- `dmasm/compiler/src/compiler/follow.rs`: `emit_after`, `emit_safe_inner`
- `dmasm/compiler/src/compiler/statements.rs`: `emit_block_inner`, `check_written_fields`
- `dmasm/compiler/src/target.rs`: `ByondVersion::derefs_untyped_later_static`
- `dmasm/reload/src/reload/locals.rs`: `later_at`
