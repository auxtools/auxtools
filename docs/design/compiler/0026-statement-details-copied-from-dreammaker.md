# Statement compilation details matched to DreamMaker

Several DM statements compile in ways the source syntax does not suggest. dmasm matches DreamMaker
on these details, except for the two deliberate divergences and the deliberate limit noted below.

- **Local declarations:** Locals without a value are initialized to `null` only after the first
  `for` loop with a head, label, `switch`, or `pick()` in the proc. A `for ()` with no head does
  not count. DreamMaker refuses any local declaration whose name is already visible at that point
  (a visible local, proc static, or parameter) with "duplicate definition", including in nested
  blocks, `var/static` and `var/const`, repeated names in one statement (`var/a = 1, a = 2`),
  `catch(var/...)`, and variables declared in `for` heads (`for (var/i = ...)`, `for (var/i in L)`,
  `for (var/i in A to B)`, and both names of `for (var/k, v in L)`). Reusing a name after the
  earlier declaration's block has ended (such as after an `if` or `for`, or in separate `if` and
  `else` branches or `switch` cases) is allowed. DreamMaker also refuses locals named `src`, `usr`,
  `args`, `world`, or `null` (and, from BYOND 516, `caller` or `callee`) with "conflicts with
  built-in variable", unless declared with `var/static` or `var/global`. dmasm enforces the same
  rules (`Id::DuplicateDefinition`).
- **Local declarations with list sizes:** `var/L[n]` evaluates `n` and creates the list with
  `EmptyList`. With two or more sizes (`var/L[2][3]`), DreamMaker compiles `new /list(2, 3)` instead
  (`PushVal /list`, the sizes, `New`). An empty size is skipped, so `var/L[][3]` compiles like
  `var/L[3]`. Inside a loop, and wherever locals without a value are initialized to `null` (under
  the **Local declarations** rule above), the variable is set to `null` first and then to the new
  list. The parser provides these sizes as `Term::SizedList`, which dmasm compiles directly. With
  both list sizes and an initializer (`var/L[f()] = list(1)`), DreamMaker assigns the initializer,
  then evaluates the sizes (provided by the parser in `VarStatement::list_sizes`) and builds the
  list (`EmptyList`, or `New` for two or more sizes), leaving it on the stack. Inside a range loop,
  whose counters live on the stack, that leftover list ends the loop after its first iteration (for
  example, `for (var/i in 1 to 3)` around it runs once). dmasm emits the same code and warns
  `ByondSizedListLeftOnStack` inside a range loop.
- **Assignment operator overloads:** An assignment operator overload (such as `operator+=`) begins
  with `. = src` at the header's line, so an overload that returns nothing leaves the variable
  unchanged.
- **`del`:** `del` writes `null` to its target place before `Del` (so `Del()` sees the place
  cleared), and deleting `src` ends the proc. When the chain before the final field includes calls
  or non-safe list elements (such as `del a.g().d`, `del a.l[1].d`, or `del a::s.g().d`), DreamMaker
  clears the place by evaluating the entire chain a second time, running those calls and list
  lookups again. It also clears through pointers (`del *p`, `del *a.v`, `del *a.o.v`, `del *a::sv`,
  and `del *a.g().d`, dereferencing computed places through `cache_key` from 516.1668) and through
  pointers whose operand has operators or parentheses (`del *(p)`, `del *p++`, `del *a.v++`,
  `del *(p++)`, `del *++p`, `del *-p`, `del *&x`, and `del *(&a.v)`). Before 516.1668, clearing
  those operator forms strips the operators and parentheses (`PushVal null; SetVar *arg(3)`), except
  `del *&x` and `del *(&a.v)`, which follow the `&` exception in
  [compiling `&` and `*` pointers](0028-pointers.md). From 516.1668, DreamMaker evaluates the whole
  operand again, operators included, and clears through `cache_key` (so `del *++p` increments `p`
  twice). DreamMaker refuses `del *a::sv` and `del *a.g().d` in 516.1668–516.1672. From 516.1668,
  `del` through a dereferenced list element (`del *l[1]`, `del *a.l[1]`, `del *args[1]`,
  `del *a.vars["v"]`, `del *a.l[i++]`, `del *a.l[1][2]`, `del *a.g().l[1]`) still differs in
  bytecode because DreamMaker uses `*cache[cache_key]`. For `del` through a safe chain (including a
  dereferenced safe chain), see
  [cache use and typing in `?.` and `?:` chains](0003-safe-navigation-chains.md).
- **Folded `if` chains:** When an `if` chain folds, a false arm after the last live arm still emits
  its jump to the end, as if an `else` were present.
- **`switch`:** `switch` lists each arm's values last to first and stores a case of `-0` as `0`.
- **`in` after an assignment:** `x = a in L` parses as `(x = a) in L`, and DreamMaker ignores the
  `in` result.
- **Assignments used as values:** For a plain `=` whose value is used (`return x.y = 1`),
  DreamMaker emits `PushTop` before the target and `SetVar` after it when the target is computed
  (its object is a stack value moved into the cache, or it is a pointer dereference), decided by
  whether emitting the target stored into the cache (`cached_values`) or gave a pointer dereference.
  A list element uses `PushTop` and `ListSet`, and any other target uses `SetVarExpr`.
- **Call statements:** An expression statement that is a proc call compiles to `CallStatement`. It
  stays `Call` in both compilers when parenthesized (`(a.g())`) or when the receiver is saved with
  `PushCache` and `PopCache` around the arguments (`l[1].g()`). Deliberate difference: dmasm also
  emits `CallStatement` for the call left by a folded `&&` or `||` chain or the chosen branch of a
  constant ternary (also inside parentheses), where DreamMaker emits `Call`, so that opcode differs.
- **Parameter defaults:** DreamMaker reads a parameter default that is a variable, or a `.` field
  chain of one, divided by a number without spaces (`a/2`, `a.b/10`) as a path, dropping the
  division. Deliberate divergence: dmasm performs the division and warns
  `ByondDefaultDivisionDropped` for any default of that shape, because the parsed tree does not
  record the spacing.

## `catch` parameters

DreamMaker refuses a `catch` with more than one parameter ("bad catch") and ignores a `;` before
the closing `)` (`catch(e;)` and parameterless `catch(;)`).

DreamMaker reduces a parameter to a single store by stripping from the outside in: parentheses,
unary operators other than `*`, assignments (dropping their right-hand side), and calls to built-in
procs with exactly one positional argument (`list(a)`, `length(a)`, `initial(a.n)`, `call(a)()`,
`new a`), which store into that argument. DreamMaker refuses built-in calls with any other
arguments, user proc calls, literals, binary operators, and ternary expressions. In the code it
skips, DreamMaker still refuses undefined variables, undefined fields, and `alist()` before BYOND
516, though it does not refuse writes to constants or check argument counts or named-argument
names. A name there resolves to the declaration in the innermost block, starting from the
`catch`'s, that declares it directly, whether earlier or later in the block (a later declaration
has no type for field checks). dmasm applies the same checks, except that DreamMaker also refuses
undefined procs and type paths there, which dmasm does not refuse anywhere.

A `var/` declaration can appear anywhere a term can in a parameter (`catch((var/e))`,
`catch(-(var/e))`, `catch(list(var/e))`). DreamMaker declares the variable in the block enclosing
the `try`, so it remains visible after the `catch` block, and treats `catch(var/static/s)` and
`catch(var/global/s)` as proc statics numbered in source order with the proc's other statics. It
refuses `const` anywhere in the path ("cannot change constant value"), and its duplicate-name check
follows the local-declaration rule above. `catch(var/e.)` stores into `.`, and list sizes
(`catch(var/list/e[3])`) cause the `catch` to store into `cache[cache_key]`. A trailing separator
after a field chain is ignored (`catch(a.n.)`), and `catch(a..)` stores into `.` through the chain.

The store names the place's variable without emitting the instructions that would evaluate the
place. That is correct for places that need nothing evaluated first: a variable, a global or
static, `.`, a chain of `.` or `:` fields from a variable, `src`, `usr`, `world`, or `global.`, and
`*` on those (from BYOND 516.1668, also on a field chain). For any other place, DreamMaker's store
writes through whatever the cache and `cache_key` last held. The fields after the last part it
would evaluate (a call, a list item, a parenthesized term, a `::` global, or the target of the last
safe access) form the stored chain (`catch(a?.p.n)` stores `cache["p"]` then `cache["n"]`), and a
place ending in a list item stores `cache[cache_key]`. At run time, a list item typically fails
with "bad index" (raised inside the handler), `catch(::gt.n)` writes into another object's `n` or
fails with "Cannot modify null.n.", and `catch(null)` fails with "writing to read-only variable".
dmasm emits the same store and warns with `ByondCatchStoresThroughCache`, matching DreamMaker's
behavior whenever the `try` block leaves the cache in the same state. Parameters with code that
DreamMaker skips warn with `ByondCatchSkipsEvaluation`.

Deliberate limit: dmasm refuses `catch(global)`, `catch(list(global))`, and `catch(var/global)`.
For these, DreamMaker writes a `SetVar` whose operand is the next instruction's opcode, so the rest
of the proc runs misaligned.

## Applies to

- `dmasm/compiler/src/compiler.rs`: `Compiler::emit_place`, `cached_values` field
- `dmasm/compiler/src/compiler/assignment.rs`: `emit_value_assignment`
- `dmasm/compiler/src/compiler/follow.rs`: the method call arms of the chain
- `dmasm/compiler/src/compiler/procs.rs`: `clear_new_vars` in `ProcCtx` (set in
  `Compiler::emit_ins` and `emit_statement`)
- `dmasm/compiler/src/syntax.rs`: `catch_declarations`, `catch_stored_name`
- `dmasm/compiler/src/compiler/statements.rs`: overload start, `refuse_visible_name`, folded `If`,
  `Switch`, `ForList`, `ForRange`, `ForKeyValue`, `TryCatch`, and `Del` arms, `emit_var_statement`,
  `is_deletable_place`, `constant_value`, `in` case and fallback arm of `emit_expr_statement_inner`,
  `path_division`, `emit_catch_store`, `catch_place`, `only_argument`, `catch_place_var`,
  `evaluated_as_dreammaker_does`, `check_skipped_catch_code`, `declared_later`
- `dmasm/compiler/src/compiler/term.rs`: the `SizedList` term
- `dmasm/reload/src/reload/global_init.rs`: `static_statements`
- `dmasm/reload/src/reload/locals.rs`: `declared`
