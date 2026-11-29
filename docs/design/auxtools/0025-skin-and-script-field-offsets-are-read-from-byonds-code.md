# Skin and script field offsets, and proc layout test baselines

The world's skin and client script fields sit in the world data block (global `G` -> holder ->
`+0x0C`), and their offsets moved between BYOND 515 and 516. The recipes extract those offsets (`F`
for the skin field, `N` for the script file count) from BYOND's machine code rather than hardcoding
them, so one signature per code shape covers 515 and 516 and survives a later move. For the script's
text and file-list fields relative to `N`, see
[client script reload](../debug-server/0044-client-script-reload.md).

## Skin and client script signatures

The skin field is read immediately after BYOND sends the skin message (`0xAF`) to a client and is
compared with `0xFFFF` (no skin). The client script sender is `cdecl`, takes a `u16` connection, and
near its start compares the `u16` file count at `N` with `0`.

- **Skin (Linux):** `mov eax,[G]; mov eax,[eax+0x0C]; mov edx,[eax+F]`
- **Skin (Windows):** `mov eax,[G]; mov ecx,[eax+0x0C]; mov eax,[ecx+F]`
- **Script (Linux from `515.1644`):** `mov eax,[G]; mov eax,[eax+0x0C]; cmp word [eax+N],0`
- **Script (Linux before `515.1644`):** `mov edx,[G]; mov eax,[edx+0x0C]; cmp word [eax+N],0`
- **Script (Windows):** `mov edx,[G]; mov ecx,[edx+0x0C]; cmp ax,[ecx+N]`

Known offsets are identical on Linux and Windows: `515.1637`–`515.1647` use `F = 0x4C` and
`N = 0x48`, and `516.1648`–`516.1689` use `F = 0x5C` and `N = 0x58`. No test compares the extracted
`F` and `N` against these values, and a signature matching the wrong code still yields some
displacement, so check the extracted offsets by hand on both a 515 and a 516 build whenever a recipe
changes.

## Proc layout test baselines

`layout_tests` in `auxtools/src/raw_types/procs.rs` check the Rust structs against numbers measured
on the `516.1688` binaries, with the Linux layout in `ExecutionContextPre1668` and the Windows
layout in `ExecutionContextPost1668`. Which builds the earlier Windows and 515 numbers came from is
not recorded. Because these tests never read BYOND, passing does not show that other builds match.

## Applies to

- `auxtools/src/registry/linux.rs`: `SKIN`, `SKIN_EARLY`, `SCRIPT`, `SCRIPT_EARLY`, and the
  `world_skin`, `world_skin_data`, `world_skin_field`, `client_script_send`, `client_script_data`,
  and `client_script_count` recipes
- `auxtools/src/registry/windows.rs`: `SKIN`, `SCRIPT`, and the `world_skin`, `world_skin_data`,
  `world_skin_field`, `client_script_send`, `client_script_data`, and `client_script_count` recipes
- `debug_server/src/skin.rs`: `field`
- `debug_server/src/client_script.rs`: `fields`
- `auxtools/src/raw_types/procs.rs`: `layout_tests`
