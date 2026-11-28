# Mapping DreamMaker debug file names to local paths

DreamMaker records a file name for each proc in the `.dmb`'s debug information, and those names do
not always match paths relative to the project directory. A nested `.dme` can include `_std/tgs.dm`
yet record it as `tgs.dm`, a file included from outside the project directory is recorded under the
name the include chain gives it with `..` components (for example,
`#include "..\testing\testing.dm"` in a `.dme` under `game/` is recorded as
`../testing/testing.dm`), and the `.dme` itself is recorded under the absolute path it had at build
time, which may not exist on the current machine.

Because of this, two included files can receive the same debug file name. For example, `map.dm`
included by the `.dme` and `_std/map.dm` included as `map.dm` by `_std/__std.dme` are both recorded
as `map.dm`. The world stores nothing else to distinguish their code, since each proc's file list
records only that name.

## How the debug server matches names

When the debug server looks up a file name for `Locate` or `LinesWithCode`, it first checks for an
exact match against its recorded debug names, ignoring case and slash direction. Only when no
recorded name matches exactly does it fall back to matching by suffix at a path separator (`/`), in
either direction: a recorded name ending in `/` followed by the requested name, or the requested
name ending in `/` followed by a recorded name. If suffix matching finds more than one distinct
recorded name (ignoring case and slash direction), the lookup is ambiguous and matches nothing. For
example, `map.dm` matches nothing when both `code/map.dm` and `_std/map.dm` are recorded, and
`../elsewhere/sub/tool.dm` matches nothing when both `sub/tool.dm` and `tool.dm` are recorded.

Both the debug server and its clients share this logic through `file_names::matching` in
`auxtools-protocol`. An unmatched `Locate` request returns no instructions rather than a new
protocol error, keeping the wire protocol and `PROTOCOL_VERSION` compatible with 4.0.0 launchers and
worlds. When a client receives no instructions, it requests the world's file names with `Files` and
runs `file_names::matching` in `Operations::unplaced` to classify the failure: the world has no line
numbers (only the launcher's helper file), the file name is ambiguous (listing the matching recorded
names), or the file has no code at that line. With mixed versions, a 4.0.0 launcher reports an
ambiguous name as having no code, and a 4.0.0 world still matches every file that fits the suffix.

## How the adapter maps names and paths

On first use, the adapter reads the `.dme`'s include list through `WorldFiles::read`, which calls
`dmasm`'s `debug_files::names`.

- **Debug names to local paths (`WorldFiles::path`):** The debug adapter resolves debug names to
  local files through the include list. Any name missing from the list is joined to the project
  directory. If that file does not exist and the cached include list is at least 5 seconds old, the
  adapter re-reads the include list. The resulting path is normalized lexically, so
  `../testing/testing.dm` under `/home/me/proj/game` gives `/home/me/proj/testing/testing.dm` rather
  than `/home/me/proj/game/../testing/testing.dm`. An editor then opens the same document a user
  opens by hand, and breakpoints set in it come back under the path the lookup below handles.
- **The `.dme`'s own name:** An absolute debug name is kept as is, unless that path does not exist
  locally and its file name matches the project's `.dme`, in which case the adapter substitutes the
  local `.dme`.
- **Local paths to debug names (`WorldFiles::name`):** A path inside the project directory is
  mapped back to its debug name using the include list, or converted to a relative path with forward
  slashes. For a file outside the project directory, an editor sends its real absolute path (for
  example `/home/me/proj/testing/testing.dm`), which the debug server's suffix match cannot connect
  to a debug name with `..` such as `../testing/testing.dm` (leaving breakpoints unverified with
  "no executable code at or after this line"). The adapter therefore computes the path relative to
  the project directory with leading `..` components (`relative_to`) and looks it up in the include
  list. For this lookup, the include list's path-to-name map holds every included file, including
  those whose debug name equals their path. If the include list names the file, its debug name is
  sent. Otherwise, the adapter sends the relative path with forward slashes so the debug server can
  resolve it by suffix, and falls back to the original path only when `relative_to` returns nothing
  (when either path is not absolute or the two share no root, such as on different Windows drives).

## Files that share a debug name

`WorldFiles::read` groups the include list by debug name using the same case- and slash-insensitive
comparison as the debug server, recording every name claimed by more than one path as a `Shared`
entry (the debug name and the files' absolute paths in include order). Two paths count as different
files only when both the paths themselves and their canonical paths differ, so a single file
included under two spellings (such as through a symbolic link or with different letter case on
Windows) is not recorded as shared. Because the debug server would apply a breakpoint in any of
those files to all of them, and a stack frame cannot be attributed to a single file, the adapter
refuses shared names.

- `WorldFiles::name` checks the outgoing name against the include list's debug names with
  `file_names::matching` and returns `Shared` whenever the match resolves to a shared name. Because
  the debug server uses the same matching rule, every lookup it would route to a shared name is
  refused: a path whose own debug name is shared, an unincluded file whose relative path equals or
  ends in a shared name (such as `other/twin.dm` when `twin.dm` is shared), and a CLI relative path
  naming one of the files. This refusal applies whenever any candidate returned by
  `file_names::matching` is shared, even if the match is ambiguous. Because the include list also
  contains files with no code that the debug server does not know, a lookup that is ambiguous
  against the include list can be unique in the debug server (for example, `a/b/twin.dm` when
  `twin.dm` is shared and an included `b/twin.dm` contains only defines). `WorldFiles::path`
  likewise returns `Shared` for any shared debug name.
- Breakpoints in such a file are not sent to the world. Each stays unverified with a message naming
  the debug name and the files that share it.
- `breakpointLocations` returns no lines for such a file.
- Stack frames, logpoint output, and runtime error locations in such a file receive a source with
  the debug name and no path instead of pointing to one of the files. `loadedSources` lists all of
  the files.
- The first time the adapter encounters a shared name (on any read of the include list), it logs one
  message to the Debug Console naming the files and stating that breakpoints cannot be set in them
  and that stack frames, log output, and runtime errors in them show no source file
  (`WorldFiles::unreported`, `with_files`).

Encountering a shared name does not trigger a re-read of the include list, because the running world
keeps the debug names it was built with and can still hold both files' code under the old name even
after the `.dme` is edited. Instead, the adapter clears the cached include list with
`WorldFiles::forget` when reconnecting after a reboot, since a reboot loads the `.dmb` again and it
may have been rebuilt. The next lookup reads the include list again, and reconnection re-applies
every breakpoint so previously refused breakpoints verify once their names are unique. A refusal
therefore lasts until the world reboots or a new debugging session builds a fresh `WorldFiles` on
its first connection (`start_code`).

## How the CLI maps file locations

In `wait pause --break` and `trace`, `Place` parses any location ending in `:` followed by a line
number as a file and line, regardless of what it starts with. Otherwise, a location starting with
`/` or `(` is parsed as a proc path. A proc path cannot end in `:` and a line number because a
definition index is written `#N` and the only proc name with a colon is `operator:=`. Treating
every location starting with `/` as a proc path would break absolute file paths on Linux, where
`--break /home/me/proj/code/map.dm:12` would fail with "the world has no proc
/home/me/proj/code/map.dm:12".

`World::name_in_world` queries the world for its `.dmb` path (`WorldInfo`) and uses the `.dme` with
the same name beside it, following the adapter's default when its launch configuration omits `.dme`.
Every file location passes through `WorldFiles::name`. An absolute path resolves to its debug name
from the include list, falling back to a path relative to the `.dmb`'s directory and then to the
unchanged path. A relative path is resolved against the `.dmb`'s directory: if the include list
names that file, its debug name is sent (`_std/map.dm` maps to `map.dm`), and otherwise the path is
sent as typed with forward slashes. If the `.dme` does not exist, the include list is empty and only
the relative path is computed. If the world's `.dmb` is unknown, the location is sent as typed. A
shared name fails with "cannot set breakpoint at" and the location, followed by the message the
adapter shows on a shared-name breakpoint and the same advice that ends the adapter's Debug Console
notice (`SHARED_REMEDY`). An ambiguous name fails with the matching recorded names, and specifying
one of those names sets the breakpoint.

## Applies to

- `auxtools-protocol/src/file_names.rs`: `matching`, `normalized`, `Ambiguous`
- `debug_server/src/server/code.rs`: `procs_in`
- `auxtools-cli/src/client/ops.rs`: `Operations`, `unplaced`, `Unplaced`
- `auxtools-cli/src/adapter/files.rs`: `WorldFiles`, `WorldFiles::read`, `WorldFiles::path`,
  `WorldFiles::name`, `WorldFiles::forget`, `WorldFiles::unreported`, `Shared`, `relative_to`,
  `same_file`, `STALE`
- `auxtools-cli/src/adapter.rs`: `with_files`, `source_named`, `apply_breakpoints`, `SHARED_REMEDY`,
  `loaded_sources`, `breakpoint_locations`
- `auxtools-cli/src/adapter/lifecycle.rs`: `connected`
- `auxtools-cli/src/cli.rs`: `Place`, `World::name_in_world`, `nowhere`
