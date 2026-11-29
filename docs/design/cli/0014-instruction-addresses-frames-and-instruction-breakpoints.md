# Instruction addresses and instruction breakpoints

DAP names instructions by string memory references and resends the full list of instruction
breakpoints on every change, while hot reload replaces a proc's bytecode and keeps old code alive
for sleeping procs until reboot. auxtools packs each instruction's location into one `u64` address
so instruction breakpoints survive reloads (for frame IDs, see
[identifying frames by BYOND proc instance ID](../debug-server/0001-identify-frames-by-proc-instance-id.md)).

## Instruction addresses

An instruction address packs the proc ID (high 32 bits), code ID (next 16 bits), and instruction
offset (low 16 bits) into a `u64`. Offsets count 4-byte words, both here and in profiler records.
DAP memory references and instruction pointer references use this encoding.

Code ID `0` is the proc's current code, while non-zero IDs refer to older versions kept until
reboot, so their addresses remain valid only until the world reboots. The last ID (`UNNUMBERED`)
represents old code that ran after all other IDs were used, and no request can name it.

A hot reload never changes a proc's ID, so only the code ID and offset of an address can change.

## Instruction breakpoints

- An instruction breakpoint is accepted only at the start of an instruction, because placing one
  inside an instruction would overwrite operands.
- Because the proc ID never changes, the debug adapter finds where a reload left a breakpoint by
  keeping the originally requested address and replacing its low 16 bits with the claim's current
  offset.
- On a DAP resend, an incoming entry matches an existing breakpoint when it asks for either the same
  address or the address a reload moved that breakpoint to. Because one breakpoint's moved address
  can equal another's requested address, the list is paired twice (requested first then moved, and
  the reverse). The pairing with more matches wins, with ties broken in favor of requested-first. A
  matched breakpoint keeps its ID and therefore its hit count (see
  [breakpoints as separate, client-owned instruction claims](0008-breakpoints-are-separate-claims-owned-by-a-client.md)).
- A breakpoint whose code a reload removed stays unverified.

## Applies to

- `auxtools-protocol/src/messages.rs`: `address`, `from_address`, `CodeRef`
- `auxtools-cli/src/adapter.rs`: `live_address`, `set_instruction_breakpoints`,
  `apply_instruction_breakpoints`
- `debug_server/src/server/code.rs`: `UNNUMBERED`
