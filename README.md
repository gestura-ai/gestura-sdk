# gestura-sdk

The Gestura **Shared Semantic Protocol (SSP)** and the SDKs that speak it — the one contract shared by the Haptica Harmony B1 ring firmware, the hosts (Gestura.app, the Nova phone app), the simulator, and every *intent target* (in-app handlers, MCP tools, BLE nodes such as the '64 Nova car node).

Everything here is the canonical source of truth: the ring firmware and the simulator mirror it, never the other way round. Vocabulary or shape changes follow the shared-contract rule — propose → cross-check with the firmware lane → confirm → land here first.

| Package | What | Status |
|---|---|---|
| [`crates/gestura-protocol`](crates/gestura-protocol) | Rust codec/types: envelopes, gestures, haptics, trust ladder, ring config, raw sensor frames, **v0.4 intent layer** (`Intent`, `IntentResult`, `Manifest`, `ManifestRef`, `Telemetry`, `Alert`). No transport, no async; compiles to WASM untouched. | v0.4.1 — protocol **SSP 0.4.0** (ratified 2026-09-25) |
| [`crates/gestura-device`](crates/gestura-device) | Device files, the descriptor, and `DeviceLink`/`DeviceSession`: one interface for real and simulated devices. No I/O; compiles to WASM. See [`docs/DEVICES.md`](docs/DEVICES.md). | 0.1.0 — proposal |
| [`sdk/typescript`](sdk/typescript) | `@gestura/ring-sdk`: W3C-style event API over the Rust core compiled to WebAssembly (inlined, no bundler plugin). Transports: in-memory mock, Tauri (gestura-gui raw GATT passthrough), the desktop simulator over WebSocket; Web Bluetooth next. | 0.4.1 — not on npm yet; the package is in each [release](https://github.com/gestura-ai/gestura-sdk/releases) |
| [`schemas/`](schemas) | JSON Schema (draft 2020-12) generated from the Rust types for `Intent`, `IntentResult`, `Manifest`, `ManifestRef`, `Telemetry`, `Alert`. Regenerate with `cargo run -p gestura-protocol --features schema --example gen-schemas`; CI fails if they drift. | generated |
| [`conformance/`](conformance) | Golden wire vectors. `v0.4/` covers every intent-layer envelope; the crate's tests decode and re-encode each one byte-for-byte. Ring cases that the firmware and the simulator both run are in `crates/gestura-device/conformance/`. The firmware's own vectors stay in its `conformance/`. | v0.4 |
| [`registry/`](registry) | Manifest registry: known target manifests keyed by `(target_id, manifest_version, sha256)`, so a host can resolve a BLE node's `ManifestRef` without fetching the manifest over GATT. | skeleton |
| [`docs/PROTOCOL.md`](docs/PROTOCOL.md) | The protocol reference (GATT allocation, envelopes, vocabularies, trust, C3 byte map). | canonical |
| [`docs/ssp-v0.4-intent-layer.md`](docs/ssp-v0.4-intent-layer.md) | The ratified v0.4 design: why an intent layer, types, core vocabulary, binding profiles, router contract, safety classes, BLE target device class, landing plan. | ratified 2026-09-25 |

Planned in this repo (see the landing plan in the v0.4 doc; `sdk/python/PLAN.md` is the Python SDK plan): `crates/gestura-intent` (core vocabulary, binding profiles, resolver, policy, result→haptic — pure and WASM-clean, exported to TS/Python), Python bindings, and `gestura-target-c` for embedded targets once the firmware's `device_core` is opened.

## Build

```bash
cargo test --workspace                         # native
cargo check -p gestura-protocol --features wasm --target wasm32-unknown-unknown
cargo check -p gestura-device --target wasm32-unknown-unknown
cargo test -p gestura-protocol --features schema   # includes the schemas-up-to-date check
cd sdk/typescript && npm ci && npm run build && npm test   # wasm-pack + tsc + vitest
```

Rust 1.85+ (edition 2024). The TypeScript build needs `wasm-pack` and the `wasm32-unknown-unknown` target.

## Versioning

`gestura_protocol::SHARED_PROTOCOL_VERSION` is the protocol version carried in every envelope (`0.4.0`). Hosts never gate on it: v0.4 messages are new `event_kind`/`command_kind` tags that v0.3 peers (the ring) never see, and a v0.4 host reads a v0.3 ring unchanged. The crate's major and minor version track the protocol version; `gestura-device` has its own.

## Releases

Work goes from a feature branch into `dev`, and from `dev` into `main`, each by pull request with every check passing and an ordinary merge commit. Releases come from `main`.

1. On a branch from `dev`, set the version in `Cargo.toml` and `sdk/typescript/package.json`, and give the version its own section in `CHANGELOG.md`.
2. Merge it into `dev`, then `dev` into `main`.
3. Run the `Release` workflow on `main` with the tag, such as `v0.4.1`. It tests and builds the packages, signs them with GitHub's build provenance, checks the signatures, and leaves a **draft** release.
4. Read the draft, then publish it. Publishing makes the tag.

The workflow uploads nothing to npm or crates.io. To check a downloaded file:

```bash
gh attestation verify gestura-ring-sdk-0.4.1.tgz --repo gestura-ai/gestura-sdk
```

## History

`gestura-protocol` and `@gestura/ring-sdk` were developed in [`gestura-app`](https://github.com/gestura-ai/gestura-app) (`crates/gestura-protocol`, `sdk/typescript`) and imported here at `gestura-app@20bdfb7` on 2026-09-25 per the decision to give the SDK a standalone home; their history before that date is in that repo.

## License

[GPSL-1.1](LICENSE) — Gestura Prosperity Software License 1.1 (`LicenseRef-Gestura-Prosperity-1.1`): free for noncommercial use and for commercial use below the revenue threshold; see the license for the revenue-sharing terms above it.
