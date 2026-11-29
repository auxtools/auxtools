# World output reaches the launcher only from `dreamdaemon`

The windowed BYOND hosts, `dreamseeker` and `dreamdaemon-gui` (`DreamDaemon.exe` with its window),
display `world.log` in their own windows instead of passing it on, so the launcher receives a
world's output only from console `dreamdaemon` (`dd.exe` on Windows, and `DreamDaemon`, the only
host on Linux). `launcher_test` therefore checks forwarded output only for `dreamdaemon` or `dd`,
or on Unix, and otherwise checks only that the world exited.

## Applies to

- `tests/launcher_test/src/main.rs`: output check after `exited` in `launch`
- `auxtools-cli/src/byond.rs`: `Server::program`
