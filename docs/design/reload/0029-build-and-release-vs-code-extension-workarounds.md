# VS Code extension compatibility workarounds

The packaged VS Code extension starts the launcher as its debug adapter, populates debug
configurations, and finds hover expressions, working around six behaviors of VS Code, other
extensions, and DM syntax:

- **Executable bit on Linux:** Files inside a packaged extension can lose their executable
  permission on Linux, so `ensureExecutable` sets the launcher to mode `755` before running it
  unless it is already executable.
- **Missing `launch.json`:** When no `launch.json` exists, VS Code calls `resolveDebugConfiguration`
  with an empty configuration containing no `type`, `request`, or `name`. The extension treats that
  as the no-`launch.json` case and prompts for a world file.
- **DreamMaker language client paths:** The DreamMaker language client resolves its `CurrentDME` and
  `CurrentDMB` variables only inside its own debugger. The extension's configurations therefore call
  the language client's `dreammaker.getFilenameDme` and `dreammaker.getFilenameDmb` commands
  instead.
- **Combined `-D` define flags:** After variable substitution, the SS13 Build Flags extension's
  command gives multiple `-D` arguments in a single string. The extension splits any `defines`
  entry starting with `-D` into separate defines and drops empty entries.
- **Global hover expressions:** In DM, `::name` reads the global variable even when a local variable
  shares the same name. The hover expression search preserves a leading `::` so the debugger
  evaluates the global.
- **Ternary and member `:`:** DM uses `:` both for member access and to separate a ternary's
  branches. DreamMaker 516.1689 tells them apart by what comes directly before the colon.
  Whitespace (such as a space or tab) always makes it the ternary separator (`a ? b :c`), and an
  adjacent name always makes it member access even in a ternary's middle operand (`a ? b:c : d`
  reads `b:c`, while `a ? b:c`, `a ?b:c`, and `a ? b.c:d` fail to compile with "expected ':'").
  After `)`, `]`, a number or string literal, or a name directly after `::` (such as `::g` or
  `/datum::c`), the colon is a separator when a ternary `?` is open (`a ? l[1]:c`, `a ? (b):c`,
  `a ? g(b):c`, `a ? 1:c`, `a ? "s":c`, and `a ? ::g:c`) and member access otherwise
  (`z ? b : l[1]:c` reads `l[1]:c`, and `::g:c` outside a ternary reads `::g:c`). The hover search
  applies this rule on the current line with `separates` and `ternaryOpenAt`. `separates` treats
  whitespace or the start of the line before `:` as a separator, never treats the second colon of
  `::` as a separator, treats an adjacent name as member access, and otherwise calls
  `ternaryOpenAt` to check whether a ternary `?` is open at the colon's bracket depth.
  `ternaryOpenAt` scans left on the line, skipping strings and `::`, tracking `(` and `[` nesting,
  ignoring the `?` of `?.`, `?:`, and `?[`, and classifying earlier colons with `separates` so each
  separator closes one open `?`. A `?:` join is always member access.

## Applies to

- `editors/vscode/extension.js`: `ensureExecutable`,
  `ConfigurationProvider.provideDebugConfigurations`, `resolveDebugConfiguration`,
  `resolveDebugConfigurationWithSubstitutedVariables`
- `editors/vscode/expression.js`: hover expression search, `separates`, `ternaryOpenAt`
