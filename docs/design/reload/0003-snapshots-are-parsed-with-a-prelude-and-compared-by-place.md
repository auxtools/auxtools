# Parsing snapshots with a prelude and detecting moved code

Snapshots are parsed with SpacemanDMM, using a synthetic prelude file so conditional compilation
follows the target BYOND version rather than SpacemanDMM's defaults, and tracking moved code and
variable defaults by body comparison and source location rather than SpacemanDMM's file IDs.

## Prelude file

Codebases define linter-only items under `SPACEMAN_DMM` and branch on `DM_VERSION` and `DM_BUILD`.
Before parsing, a prelude file undefines `SPACEMAN_DMM`, sets `DM_VERSION` and `DM_BUILD` to the
target BYOND version, and adds the caller's defines. Pushing the prelude as its own file leaves the
`.dme` with the same line numbers it has on disk.

## Line moves and file numbering

The running world's bytecode records the source line of each statement, and a proc body's lines can
shift while its header stays in place (for example, when a line is added inside a comment or an
excluded `#if` branch). When files are reloaded, every unchanged body in those files is compiled
with the old code before the new definitions go in, and line moves are computed by comparing the
two. `diff` does the same for the files it is told changed. A comment edit that shifts lines
therefore updates the line numbers of procs below it even though their code is unchanged.

SpacemanDMM numbers the files it reads, so inserting an include renumbers every subsequent file
without moving any source inside those files. A variable default is recorded as moved when any of
its locations change (its own location or the location of any part of its expression).
`same_default` compares those locations by file path, line, and column rather than by SpacemanDMM's
file ID, so inserting an include does not make every default in later files appear moved.

The same location rule applies when a type's parent changes. To find code that must be checked
again, `inherited_changes` (called from `reparented_users`) compares each variable's default before
and after the change across the type and its subtypes. `same_default` (using `default_locations`)
treats two defaults as the same only when their folded values and expressions are equal and every
source location matches: the default's own location (the file and line recorded by compiled
`type::var` reads) and the location of each part of its expression. SpacemanDMM's own expression
equality ignores source locations, so those locations are compared separately by file path, line,
and column through `Snapshot::place` rather than by SpacemanDMM's file ID. Including another file
earlier in the `.dme` therefore does not make an inherited default appear changed.

## Moved defaults in incremental reloads

When an incremental reload (`Snapshot::reload_files`) reparses a file, every variable default whose
value is defined in that file before and after the edit, and whose location changed (either its own
location or the location of any part of its expression), is moved in the snapshot's object tree to
its new location with the new parse's expression. While the reload compiles, the snapshot holds the
new locations together with the reloaded procs' new code, and restores the old locations afterward.
Once the running world has applied the reload, `Snapshot::keep` makes the new locations permanent,
so code compiled by that reload or by a later one records each default's new line. The snapshot also
remembers where each moved default was when the world was built. When the world reboots, it runs the
`.dmb`'s code again, so `Snapshot::clear_patches` puts those original locations back, and
`Snapshot::without_patches` uses them as well.

Code compiled from `type::var` records lines from the default (its own line and lines inside its
expression) in its debug information (`DbgFile` and `DbgLine` instructions). When a default moves,
defaults with no expression are skipped because compiled code never records their location. For
every other moved default, hot reload checks candidate procs that read the variable with `::` and
selects those whose compiled code records any of the default's old lines (its own or one inside its
expression). A per-proc cache holds the line numbers each candidate's compiled code records, and
lines are matched by line number alone in any file because the compiler can record a default's lines
under the reading proc's own file.

Each matching proc is decided by `reader_change`, which is shared with a full parse (`const_users`).
It compares the proc's code compiled before and after the move. When the code other than its debug
lines differs, the two have a different number of debug lines, or the old lines do not map one to
one to the new ones, the proc is compiled again. When only the debug lines differ and they map one
to one, it gets a line move. When nothing differs, nothing happens. Procs in the reloaded files
whose code did not change and that read a moved default get the same `reader_change` decision after
their own line-move comparison, replacing that comparison's result, while a proc already compiled
again is left alone. This matches what a full parse does, so the incremental reload and a full parse
produce the same plan.

## Applies to

- `dmasm/reload/src/reload.rs`: `Snapshot::parse` (the `PRELUDE` file), `Snapshot::reload_files`,
  `Snapshot::keep`, `Snapshot::clear_patches`, `Snapshot::place`, default comparison in
  `compare_types`, `default_locations`, `same_default`, `reader_change`, `const_users`
- `dmasm/reload/src/reload_reparent.rs`: `inherited_changes`
