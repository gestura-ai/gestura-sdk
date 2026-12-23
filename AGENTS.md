# AGENTS.md — gestura-sdk

Canonical home of the Gestura Shared Semantic Protocol (SSP) and its SDKs. Read `README.md` for the map and `docs/ssp-v0.4-intent-layer.md` for the ratified design.

## Rules that are not negotiable

- **This repo is the contract.** The ring firmware (`haptic-basic-firmware`), the simulator (`haptic-harmony-simulator`) and the hosts (`gestura-app`, the Nova phone app) mirror what is here. A wire change is proposed here, cross-checked with the firmware lane, confirmed by the user, then landed — never landed first.
- **Nothing here talks to hardware.** `gestura-protocol` is types + codec only: no transport, no async, no I/O, and it must keep compiling for `wasm32-unknown-unknown` (`cargo check --features wasm --target wasm32-unknown-unknown`). `std::time::SystemTime::now()` traps there — keep time behind `current_timestamp_ms()`.
- **Golden vectors are the truth of the wire.** Any change to a serialized shape updates `conformance/` and `schemas/` in the same commit (`cargo test --features schema` fails on drift); ring-side vectors live with the firmware and are replayed by the simulator's CI.
- **Deprecations, not breaks.** Renames keep `#[deprecated]` aliases for one release; serde tags never change.

## Quality gates (run before every commit)

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo check -p gestura-protocol --features wasm --target wasm32-unknown-unknown
cargo check -p gestura-device --target wasm32-unknown-unknown
cd sdk/typescript && npm run build && npm test
```

## Layout

`crates/` Rust crates (`gestura-protocol`, `gestura-device`; `gestura-intent` next) · `sdk/typescript` `@gestura/ring-sdk` · `schemas/` generated JSON Schema · `conformance/` golden vectors · `registry/` known target manifests · `docs/` protocol reference + ratified designs.
