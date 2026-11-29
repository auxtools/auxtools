# Ordering stop events after resume responses

VS Code treats the response to a step or continue request as "the world is running". A `stopped`
event that arrives before that response is overwritten, so the client shows the world running while
it is paused.

Stops reach the debug adapter as `Input::Stopped` and are reported only after the response to the
resuming request. A stop the world sent before answering that request belongs to the earlier pause
and is dropped: `Debuggee::stopped_at` ignores stops numbered at or before `resumed_after`. When
a step leaves the top of the stack without pausing, the world sends `StepEnded` and the adapter
emits no event, because the client already shows the world running.

## Applies to

- `auxtools-cli/src/debuggee.rs`: `ToAdapter::input`, `Debuggee`, `Debuggee::stopped_at`
- `auxtools-cli/src/adapter.rs`: `Input::Stopped` arm of the adapter loop
- `auxtools-protocol/src/messages.rs`: `Response::StepEnded`
