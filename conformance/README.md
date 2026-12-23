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

`ring-v0.3/*.scenario` feed readings and commands to a device, one per line;
`*.expected` is what comes out. The format is the firmware's own
(`haptic-basic-firmware/conformance/`), so either side can run the other's
files. `gestura_device::conformance` hands them to Rust tests; the simulator
runs them through its generic engine, and through the firmware's code where
that is compiled in.

| Line | Means |
|---|---|
| `T <ms>` | the clock |
| `IMU <ax ay az> <gx gy gz>` | motion, in mg and thousandths of a degree a second |
| `TOUCH <touched> <position> <code>` | a touch report; code 0 none, 1 tap, 2 swipe left, 3 swipe right |
| `CFG <hex bytes>` | a write to the settings characteristic |
| `HAPTIC <json>` | a write to the haptic characteristic |

Message ids and the first line (the version of the code that ran) aren't part
of the contract.

`ring-proposed/` holds behaviour **not agreed yet**: the ring firmware of
Oct 2026 fails all four. Each moves to `ring-v0.3/` once the firmware passes
it.
