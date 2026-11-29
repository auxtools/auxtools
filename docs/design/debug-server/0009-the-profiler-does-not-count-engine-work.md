# The profiler does not count engine work between instructions

Between DM instructions, BYOND runs engine work and schedules other procs. The profiler therefore
counts the time gap before an instruction only when its frame directly follows the previous one:
the same frame under [the offset `0` rule](0001-identify-frames-by-proc-instance-id.md), a frame
called by the previous one, a caller on the profiler's call trail (a return), or the previous
frame's parent (which counts a return whose call the trail did not record, such as after the trail
was cleared or past its `MOST_CALLS` limit).

For any other frame, the profiler treats the gap as engine work, does not count it, and clears the
call trail. A gap after a sleep instruction is never counted, even when execution resumes at once.

## Applies to

- `debug_server/src/profiler.rs`: `Profiler::enter`, the `followed` test, `MOST_CALLS`
