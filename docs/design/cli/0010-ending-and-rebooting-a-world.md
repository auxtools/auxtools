# Stopping and rebooting a world through DM evaluation

The launcher stops or reboots a world by evaluating `world.Del()` or `world.Reboot()` rather than
ending the process, so the world's own shutdown and reboot code runs. That DM code can sleep, raise
a runtime error, or (for `Reboot()`) decline or delay, and a paused world would never get to run it.

Both calls go as `Request::Eval` with `ending: true`, which resumes a paused world and suppresses
pauses so sleeping shutdown code can finish. Only the debug adapter's stop and reboot requests and
CLI `stop` and `reboot` set `ending`, never user-typed evaluations. A world that obeys closes the
connection without answering, so waiting for an answer always times out on success. An answer means
the call slept or raised a runtime error, and after a failed `world.Del()`, the world and its
debugger keep running.

On a shutdown, the debug server sends `Response::ShuttingDown` to every client, then `Disconnect`,
and waits briefly for its writers to drain. It sends no `ShuttingDown` on a reboot, so clients can
tell the two apart.

## Debug adapter

- **Stop:** Sends the request without waiting for an answer and terminates the process if it has not
  exited after `TERMINATE_GRACE`.
- **Shutting down:** After `ShuttingDown`, a launched world gets the same grace period and the
  adapter does not reconnect when its connection closes. A DreamDaemon that has given up on the hub,
  or has no network, waits 20 seconds after its world ends before exiting while its debugger
  listener still accepts connections and sends a hello. A reconnecting adapter would then wait for
  an answer that never comes and stop answering its own client. An attached world's process is not
  the adapter's to end, so nothing changes for it.
- **Reboot:** Sets `rebooting` and waits for reconnection. Because `Reboot()` may decline or delay,
  `REBOOT_PATIENCE` clears `rebooting` and reports that `world/Reboot()` may still be running or
  returned without rebooting.
- **Lifecycle flags:** Ending, rebooting, shutting down, unavailable, and waiting for code are
  separate flags rather than one enum because they overlap (a world asked to stop can also be
  unavailable). `ending` stays set after the world stops until a relaunch clears it, refusing
  `restart` and `reboot` and keeping a closed connection from triggering reconnects.

## CLI `stop`

CLI `stop` sends the request and waits for the process to exit. An evaluation error not starting
with `runtime error: ` means the call slept, so the wait continues. Any other answer is reported as
`world.Del()` failing with a runtime error while the process keeps running. Because the debugger can
disconnect before the process exits, a lost connection is followed by a wait for exit. Unlike the
adapter, which terminates a world whose `Del()` sleeps forever after `TERMINATE_GRACE`, CLI `stop`
leaves it running unless `--kill` is passed.

## Applies to

- `auxtools-protocol/src/messages.rs`: `Request::Eval` (`ending` field), `Response::ShuttingDown`
- `auxtools-cli/src/client/ops.rs`: `Ending`, `Ending::request`
- `auxtools-cli/src/debuggee.rs`: `Debuggee::end`
- `auxtools-cli/src/adapter/lifecycle.rs`: `Lifecycle`, `terminate`, `terminate_overdue`,
  `world_shutting_down`, `exit_overdue`, `outliving_its_world`, `reboot`, `reboot_overdue`,
  `restart`, `relaunched`, `connection_closed`, `TERMINATE_GRACE`, `rebooting`
- `auxtools-cli/src/cli/stop.rs`: `ended_by`, `stop`
- `debug_server/src/server/sessions.rs`: `world_shutting_down`
- `debug_server/src/launched.rs`: `world_del`
- `debug_server/src/server/pause.rs`: ending path of `handle_breakpoint`
