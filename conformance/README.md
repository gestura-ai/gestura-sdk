# Conformance vectors

`v0.4/*.json` — one golden envelope per v0.4 message shape, written by
`cargo run -p gestura-protocol --features hash --example gen-vectors` from
`gestura_protocol::samples` and checked by `crates/gestura-protocol/tests/conformance_v04.rs`:
every file must be byte-identical to what the crate serializes, must decode
through the same entry points hosts use (`decode_event_envelope`, typed
command envelopes), and `manifest_ref.json` must verify against
`manifest.json`. A wire shape cannot change without these files changing in
the same commit.

Ring-side vectors (gesture envelopes, haptic acks, C3 sensor frames) live with
the firmware (`haptic-basic-firmware/conformance/`) and are replayed through
the simulator's embedded device core in its CI.

## Ring cases

`crates/gestura-device/conformance/ring-v0.3/*.scenario` feed settings and commands to a device, one per line;
`*.expected` is what comes out. The format is the firmware's own
(`haptic-basic-firmware/conformance/`), so either side can run the other's
files. `gestura_device::conformance` hands them to Rust tests, and the simulator
runs them. They cover messages only: which touch or movement is a gesture is up
to each device.

| Line | Means |
|---|---|
| `T <ms>` | the clock |
| `CFG <hex bytes>` | a write to the settings characteristic |
| `HAPTIC <json>` | a whole haptic command |
| `WRITE <text>` | one write to the haptic characteristic, which may be a piece of a command. Answered with `WROTE <ATT error>`, after any ack |

Message ids and the first line (the version of the code that ran) aren't part
of the contract.

Ring firmware 0.2.0 passes all of them. Its own runner doesn't know `WRITE`
yet; the answers in `long-command.expected` came from its write handler.
