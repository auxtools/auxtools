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

DreamMaker allows a proc to reference a static local declared later in the same block, including in
static initializers (see
[matching `static` and `const` locals by enclosing blocks](../reload/0016-static-and-const-locals-are-matched-by-their-blocks.md)).
For example, it builds `. = letters` followed by `var/static/list/letters`, `. = SL.len` followed by
`var/static/list/SL = list()`, and `. = s.x` followed by `var/static/datum/w/s` (including inside a
`for` body). It refuses a static declared inside a nested `if` block and referenced after that
block. dmasm simplifies this check by accepting a bare name whenever the proc declares a `static` or
`const` local of that name anywhere in its body, compiling it as a read of the global slot (see
[reading static and const variables from global slots](0004-statics-and-consts-are-read-from-global-slots.md)).

DreamMaker performs no field checks at all on a chain starting from a `static` or `const` local
named before its declaration, including in static initializers (for example, `. = S.x` before an
untyped `var/static/S`, `. = S.nonexistent` before `var/static/datum/w/S`, and `. = K.x` before
`var/const/K = 3`). When a bare name resolves only to such a later local, including later statics
and consts passed for a static's initializer, dmasm sets `Compiler::unchecked_fields` and skips
every field check for the rest of that statement.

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
- A `static` or `const` local declared inside a nested `if` block and named after that block

## Applies to

- `dmasm/compiler/src/compiler/procs.rs`: `find_var`, `body_statics`, `later_static`, `term_type`,
  `names_variable`, `check_field`, `declared_on`, `names_declared`
- `dmasm/compiler/src/compiler.rs`: `emit_find_var`, `Compiler::unchecked_fields`
- `dmasm/compiler/src/compiler/follow.rs`: the `Field` arm of `emit_after`, `emit_safe_inner`
- `dmasm/compiler/src/compiler/statements.rs`: `check_written_fields`
