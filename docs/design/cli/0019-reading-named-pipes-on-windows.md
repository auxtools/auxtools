# Reading and canceling Windows named pipe I/O

On Windows, named pipes have two constraints: a read cannot time out, and `CancelIoEx` cannot cancel
a read that has not started yet, so a read starting just after the cancel would block forever.

To enforce the handshake timeout, `read_hello` reads on a dedicated thread while the caller waits on
a channel with `HELLO_PATIENCE`. On timeout, the caller hangs up, which ends the reading thread.

To avoid races with new reads, each read is counted before its hung-up check, and hanging up loops
`CancelIoEx` until the count reaches zero (`cancel_reads`). Any later read sees the hung-up flag and
returns without blocking.

## Applies to

- `auxtools-cli/src/local.rs`: `read_hello`, `Shared`, `Connection`, `cancel_reads`
