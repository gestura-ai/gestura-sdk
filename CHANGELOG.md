# Changelog

All notable changes to this repository are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.0.0/); crate versions track
the protocol version they implement.

## [Unreleased]

### Added
- Haptic pattern `alert`: one steady buzz of half a second, in `SemanticHapticPattern`, the device files, the B1's file, the shared ring cases and the TypeScript SDK (`sendHaptic("alert")`). A ring whose firmware doesn't know it answers with an error and plays nothing. Rust code that matches on every pattern needs one more arm.

## [0.4.1] - 2026-12-23

### Added
- `gestura-device`: device files (`*.device.json`), private overlays, options, a self-description for unregistered hardware, and `DeviceLink`/`DeviceSession`, one interface for a real and a simulated device. Files for the B1 and a made-up desk dial. Design in `docs/DEVICES.md`; characteristic C4 in it is **proposed, not ratified**.
- `crates/gestura-device/conformance/ring-v0.3/`: cases for settings and haptic commands, shared by the ring firmware and the simulator.
- `@gestura/ring-sdk/simulator`: connects to the desktop simulator with no Bluetooth.
- Releases: the `Release` workflow builds the packages, signs them with GitHub's build provenance and prepares a draft.

### Changed
- The license is now Apache 2.0, in place of the Gestura Prosperity Software License 1.1.

### Fixed
- A state message with a word in `degraded_modes` that the SDK doesn't know is read, and the word is kept (`DegradedMode::Other`). Before, the whole message was lost.
- Custom waveforms reach the ring. A long haptic command now goes out as several writes that the ring joins; before, it was one write that Bluetooth can't carry. A TypeScript transport can say how much one write takes with `maxWriteLength`.
- `docs/PROTOCOL.md` said long writes carry waveform commands, and that haptics need an enrolled host. It now says what ring firmware 0.2.0 does.

## [0.4.0] - 2026-09-25

### Added
- Repository bootstrapped as the standalone home of the Shared Semantic Protocol and SDKs (decision 2026-09-24): `gestura-protocol` and `@gestura/ring-sdk` imported from `gestura-app@20bdfb7`, plus `docs/PROTOCOL.md` and the ratified v0.4 design document.
- **SSP v0.4 intent layer** in `gestura-protocol` (ratified 2026-09-25): `Intent`, `IntentSource`, `IntentEvidence`, `IntentContext`, `IntentResult`, `IntentStatus`, `Manifest`, `ManifestRef`, `ActionSpec`, `SafetyClass`, `TelemetrySpec`, `AlertSpec`, `AlertSeverity`, `Telemetry`, `Alert`, `Modality`; new envelope tags `intent_result`, `telemetry`, `alert`, `manifest`, `manifest_ref` (events) and `intent` (command); the reserved namespaces `core.*`, `assistant.*`, `vehicle.*`, `media.*`, `home.*` and the core vocabulary constants; `SHARED_PROTOCOL_VERSION` is `0.4.0`.
- `DeviceEvent` / `DeviceCommand` are the names of the envelope payload enums; `SimulatorEvent` / `SimulatorCommand` remain as deprecated aliases for one release (wire unchanged).
- JSON Schema for the intent-layer types (`schemas/`, feature `schema`, drift-checked in CI) and golden conformance vectors (`conformance/v0.4/`) with byte-for-byte round-trip tests.
- Manifest registry skeleton (`registry/`) with the first entry, the Gestura.app assistant target.
- CI: native tests, clippy `-D warnings`, fmt, wasm32 check, schema drift check, TypeScript build/test/pack smoke, vr-hand example build.
