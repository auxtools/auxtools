# Reading and canceling Windows named pipe I/O

On Windows, named pipes have three constraints: a read cannot time out, `CancelIoEx` cannot cancel
an operation that has not started yet (nor wait for a cancelled one to finish), and cancelling I/O
does not close the pipe handle, so the peer does not see EOF while `Shared` is still held.

To enforce the handshake timeout, `read_hello` reads on a dedicated thread while the caller waits on
a channel with `HELLO_PATIENCE`. On timeout, the caller hangs up, which ends the reading thread.

On Windows, `Connection` guards its `Option<Stream>` with an `RwLock`. Each `read`, `write`, and
`flush` checks `hung_up`, takes a shared read lock, checks `hung_up` again, runs the operation, and
maps only failed operations after hang-up to `NotConnected` so completed transfers are preserved.
`Shared::hang_up` sets `hung_up` and loops on `try_write`: while an operation still holds a shared
lock it briefly takes `try_read` to call `CancelIoEx` and sleeps, and once `try_write` succeeds it
takes the stream, calls `skip_linger`, and drops it so the peer sees EOF immediately. Unix keeps a
direct `Stream` because `shutdown(SHUT_RDWR)` cancels reads and sends EOF without locking.

## Applies to

- `auxtools-cli/src/local.rs`: `read_hello`, `Shared`, `Shared::hang_up`, `Connection`
