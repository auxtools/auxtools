# A breakpoint opcode never reaches BYOND

A breakpoint replaces the first word of an instruction with `OPCODE_DEBUG_BREAK` (`0x1337`) and each
of its operand words with `OPCODE_DEBUG_OPERAND` (`0x1338`), storing the original words by address
in `ORIGINAL_BYTECODE`. BYOND does not recognize these opcodes and terminates a proc with a
bad-instruction error if it executes one. Because DM code can also continue running after
`world/Del` while the debugger is shutting down, every code path must ensure BYOND never sees a
breakpoint opcode.

- When the instruction hook encounters a breakpoint, it copies the original instruction back into
  place before BYOND executes it and appends the instruction's address to the stepper's
  `stepped_over` list. At the start of the next hook call, in any frame, the hook re-arms every
  listed address that still has a breakpoint in `ORIGINAL_BYTECODE` and empties the list, skipping
  any address whose breakpoint was removed in the meantime. Because the breakpoint words for a given
  instruction length are fixed, storing only the address is enough. Using a list lets several
  addresses wait at once (for example, when an evaluation during a pause steps over another
  breakpoint) without writing an earlier restore back early to make room. The list is not kept per
  frame. If it were, a call made by the stepped-over instruction would run without the breakpoint
  and miss it on recursion, and a frame that returns, throws, sleeps, or is terminated at that
  instruction would leave the breakpoint disarmed (permanently if the frame ends there, or until it
  runs again if it sleeps).
- After handling any pause earlier in the same hook call, the hook re-reads the opcode because the
  pause may have placed a breakpoint on the instruction about to execute. If so, it restores the
  original instruction in the same way.
- At shutdown, `instruction_hooking_shutdown` removes all breakpoints so code running after
  `world/Del` cannot hit one that nothing handles.
- When the debugger gives up after repeated panics (see
  [stopping panics and world shutdowns at `guard`](0016-panics-and-world-ends-stop-at-guard.md)), it
  removes all breakpoints before it stops handling instructions.

Any code path that disables the instruction hook must remove all breakpoints first. The hook's fast
path, `passes`, must also never skip an instruction while `stepped_over` is non-empty, or those
breakpoints would not be re-armed.

## Applies to

- `debug_server/src/instruction_hooking.rs`: `OPCODE_DEBUG_BREAK`, `OPCODE_DEBUG_OPERAND`,
  `ORIGINAL_BYTECODE`, `arm`, `Stepper::stepped_over`, `Stepper::step_over_breakpoint`,
  `Stepper::rearm_stepped_over`, `hook_instruction`, `instruction_hooking_shutdown`, `passes`,
  `Server::handle_instruction`
- `debug_server/src/lib.rs`: panic limit in `settle`
