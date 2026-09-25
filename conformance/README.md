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
