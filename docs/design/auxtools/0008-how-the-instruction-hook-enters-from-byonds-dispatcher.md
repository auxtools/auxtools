# Entering the instruction hook from BYOND's dispatcher

BYOND's dispatcher (`execute_instruction`) keeps the frame and opcode in registers and leaves `EAX`,
`ECX`, and `EDX` live across the dispatch jump. Because no Rust calling convention matches, auxtools
enters its instruction hook through assembly stubs. `detour` first patches the dispatcher's opcode
jump table and falls back to detouring the whole function when the table cannot be found or used.

The frame and opcode registers are `EDI`/`EDX` on Windows, `EDI`/`ECX` on Linux before `515.1644`,
and `ESI`/`EBX` on Linux from `515.1644`.

## Jump-table stubs and page permissions

Every original table entry must lie within `0x100000` bytes of the dispatcher (BYOND's own entries
are within `0x1A000` on every supported build) so stubs are never chained and one instruction cannot
be dispatched forever. If another library has already patched the table, its entries lie outside
BYOND's interpreter, so `take_table` refuses the table and that library's copy of auxtools falls
back to the whole-function detour.

To avoid a call per instruction, the stubs and `about_to_run` read the bytecode pointer at frame
offset `0x10` and the bytecode offset at `0x14` directly. Before installing, `take_table` checks
that byte 3 of the dispatcher is `0x14` and byte 6 is `0x10` (its first two frame reads), because
two of the registry's dispatcher signatures (Linux 516 and Windows) leave those displacements as
wildcards. A build with a different frame layout or register assignment needs new stubs and a new
assembly entry, and this check refuses the table stubs if the layout moves.

Each stub pushes `EAX`, `ECX`, `EDX`, and the frame before calling into Rust and restores them
afterward because the dispatcher keeps those registers live, and the 16 bytes pushed keep the Linux
stack 16-byte aligned at the call. If the handler changed the bytecode, offset, or opcode, the stub
re-dispatches from the start of the dispatcher, and otherwise it jumps to BYOND's original entry.

A jump table can share memory pages with executable code (for example in Windows BYOND), so making
it writable must never remove execute access, or the process crashes. On Linux, `writable` reads
`/proc/self/maps` and fails without changing anything when it cannot confirm the pages' current
protection, because a wrong guess could strip execute access from code. On Windows, `writable`
requests `PAGE_EXECUTE_READWRITE` first and only then narrows pages that were data-only back to
read-write, so code pages never lose execute access even briefly.

## Whole-function detour and limits

The whole-function entry (`execute_instruction_hook`) has no standard calling convention and must
never be called from Rust. After calling `handle_instruction`, it moves `EAX` back into the frame
register, so `handle_instruction` must return the frame in `EAX`. As a deliberate limit,
`handle_instruction` returns the frame it was called with and does not follow a frame switch. The
instruction handler runs without a panic guard, so a panic escaping it aborts the world process.

## Applies to

- `auxtools/src/instruction_hook.rs`: `take_table`, `writable`, `detour`, `handle_instruction`,
  `instruction_dispatched`, `about_to_run`, `FrameStart`, `MOST_OPCODES`, `table_stub!`,
  `unknown_stub!`, `execute_instruction_hook`
- `auxtools/src/instruction_hook/`: platform assembly entry files
- `auxtools/build.rs`: assembly compilation
