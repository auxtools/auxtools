# Length-prefixed protocol frames

The wire carries serde types encoded with bincode. Because bincode does not delimit messages, each
message is framed as its byte length (little-endian `u32`) followed by the payload, and lengths over
`MAX_MESSAGE_LEN` are refused on both sending and reading.

The read buffer grows as bytes arrive instead of allocating the announced length up front, so a
corrupt or hostile length header with no data behind it allocates nothing. After any framing or
decoding error, the next message boundary is unknown, so the connection must be closed. Never skip a
bad message and continue.

## Applies to

- `auxtools-protocol/src/framing.rs`: `frame`, `write`, `read`, `MAX_MESSAGE_LEN`
