# Shared Semantic Protocol v0.4 — Intent layer (RATIFIED 2026-09-25)

**Status:** **RATIFIED by Brandon 2026-09-25** ("Ratify v0.4 now") after the §10 answers (recorded verbatim in §10) and the platform lane's verification of the two gating cross-check items §9.1 and §9.5 against the firmware source `d98e63c` and its golden vectors (evidence in §9). §9.2–9.4, §9.6 and the new §9.7 are post-fab firmware proposals. Drafted 2026-09-24 by the platform lane per the shared-contract rule (propose → cross-check → confirm → land in crate + simulator + firmware together). Nothing is implemented yet; §11 is the landing plan. Decisions already taken that this builds on: SDK home = standalone `gestura-sdk` repo; firmware `device_core` + `conformance/` to be opened; Nova phone app on Tauri 2 mobile (all 2026-09-24).

**Scope of the change:** additive. The v0.3.0 envelope, the ring's GATT allocation (BC–C3), the gesture and haptic vocabularies, `RingConfig`, C3 frames, acks and the trust ladder are untouched. v0.4 adds a host-side and target-side layer above them: *intents*, *intent results*, *target manifests*, *telemetry* and *alerts*, plus one new device class for non-ring nodes. `SHARED_PROTOCOL_VERSION` becomes `0.4.0` only when all three lanes land it; v0.3.0 peers keep working because every v0.4 message is a new `event_kind`/`command_kind` tag they never see.

**What the ring does NOT need to know:** anything in this document. The ring stays a gesture-in / haptic-out device. Intents are minted by hosts (phone app, Gestura.app) from ring gestures, voice and UI, and executed by *targets* (in-app handlers, MCP tools, the Nova car node). The firmware cross-check items are in §9.

---

## 1. Why an intent layer (one paragraph)

The ring has seven input symbols and four output symbols. Meaning has to come from context, and today it lives in per-app code: `gestura-core-intent` flattens a gesture to a one-word label, the GUI maps it to an enum, the TS SDK to an event name. Nothing carries *what the user wants*, *which target should do it*, *whether they are allowed to*, or *what happened*. The Nova use case (double-tap → cutouts, swipe → overdrive, "open the cutouts" by voice → the same handler, engine alerts → haptics, all gated on a bonded ring) cannot be expressed without those four things. The intent layer makes them wire-level data so every host and target shares one definition.

## 2. Definitions

| Term | Meaning |
|---|---|
| **Intent** | What the user wants, independent of how they said it. Namespaced verb + typed params + provenance + context + TTL. |
| **IntentResult** | What happened: status, reason, feedback hint, optional data. Correlates by `intent_id`. |
| **Target** | Anything that executes intents: an in-app handler, an MCP tool, an A2A agent, a BLE node (car). Identified by `target_id`, described by a **Manifest**. |
| **Manifest** | A target's self-description: id, class, the actions it accepts (with JSON-Schema params), each action's safety class and minimum trust, the telemetry/alerts it emits. Doubles as an LLM tool schema. |
| **Binding profile** | Data (not code) mapping gestures to intents under context predicates. |
| **Router** | Host component: resolve target → authorize → dispatch → await result → map to haptic → emit lifecycle events. |
| **Safety class** | `info` / `comfort` / `motion` — declared per action in the manifest; drives trust, TTL and interlock requirements. |

## 3. Types (Rust, `gestura-protocol`; serde shapes are the wire)

```rust
/// Namespaced action verb: `<namespace>.<path>`, lowercase, dot-separated,
/// e.g. "core.confirm", "vehicle.exhaust.cutouts.toggle".
pub type ActionId = String;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modality { Gesture, Voice, Chat, Ui, Agent }

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IntentEvidence {
    /// The ring gesture that produced this intent (typed, not a label).
    Gesture { gesture: SemanticGesture, confidence: f32, device_uptime_ms: u64 },
    /// Recognised speech / typed text.
    Utterance { text: String, confidence: f32 },
    /// A UI control or an agent decision.
    Ui { control: String },
    Agent { agent_id: String },
}

#[derive(Serialize, Deserialize)]
pub struct IntentSource {
    pub modality: Modality,
    /// Ring / phone / app instance that minted the intent.
    pub device_id: String,
    pub evidence: IntentEvidence,
    /// Trust the minting host observed for the ring at mint time
    /// (a REAL ring reports only discovered/bonded/revoked).
    pub ring_trust: Option<TrustState>,
}

#[derive(Serialize, Deserialize)]
pub struct IntentContext {
    /// Active binding profile that produced this intent, if any.
    pub profile: Option<String>,
    /// Requested target; `None` lets the router resolve.
    pub target_id: Option<String>,
    /// For confirmations/cancellations: the intent or prompt being answered.
    pub pending_ref: Option<String>,
    pub session_id: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Intent {
    pub id: String,                       // uuid v4
    pub action: ActionId,
    #[serde(default)]
    pub params: serde_json::Map<String, serde_json::Value>,
    pub source: IntentSource,
    pub context: IntentContext,
    /// Combined confidence (evidence × mapping), 0–1.
    pub confidence: f32,
    /// Host wall-clock ms at mint (envelope timestamp is the transport's).
    pub issued_at_ms: u64,
    /// Validity window; a target MUST refuse an intent older than this.
    pub ttl_ms: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntentStatus {
    Ok, Denied, Failed, NeedsConfirmation, Unroutable, Expired,
}

#[derive(Serialize, Deserialize)]
pub struct IntentResult {
    pub intent_id: String,
    pub status: IntentStatus,
    pub reason: Option<String>,
    /// Haptic the router should play; targets MAY suggest, router decides.
    pub feedback: Option<SemanticHapticPattern>,
    pub data: Option<serde_json::Value>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SafetyClass { Info, Comfort, Motion }

#[derive(Serialize, Deserialize)]
pub struct ActionSpec {
    pub action: ActionId,
    pub title: String,
    pub description: String,
    /// JSON Schema for `params` (draft 2020-12 subset: object/number/
    /// string/boolean/enum).
    pub params_schema: serde_json::Value,
    pub safety: SafetyClass,
    /// Minimum ring trust the TARGET requires (it enforces this itself).
    pub min_trust: TrustState,
    /// Max age the target accepts; router clamps `ttl_ms` to this.
    pub max_ttl_ms: u32,
}

#[derive(Serialize, Deserialize)]
pub struct Manifest {
    pub target_id: String,                // e.g. "vehicle:nova-1964"
    pub class: String,                    // "vehicle" | "app" | "mcp" | "agent" | …
    pub name: String,
    pub protocol_version: String,         // "0.4.0"
    pub actions: Vec<ActionSpec>,
    pub telemetry: Vec<TelemetrySpec>,
    pub alerts: Vec<AlertSpec>,
}

/// Small, fixed-size pointer to a manifest, so a BLE node can describe
/// itself inside one ATT read (≤ 512 B) and the host can decide whether it
/// already holds the full manifest (§8, decision §10.4).
#[derive(Serialize, Deserialize)]
pub struct ManifestRef {
    pub target_id: String,
    pub manifest_version: u32,
    /// SHA-256 of the UTF-8 JSON of the `Manifest` value, lowercase hex.
    pub sha256: String,
    /// Byte length of that JSON — lets the host size the chunk fetch.
    pub size: u32,
}

#[derive(Serialize, Deserialize)]
pub struct TelemetrySpec { pub key: String, pub unit: String, pub description: String }

#[derive(Serialize, Deserialize)]
pub struct AlertSpec { pub key: String, pub severity: AlertSeverity, pub description: String }

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertSeverity { Info, Warning, Critical }

#[derive(Serialize, Deserialize)]
pub struct Telemetry {
    pub target_id: String,
    pub values: serde_json::Map<String, serde_json::Value>,   // key → number/string/bool
    pub device_uptime_ms: u64,
}

#[derive(Serialize, Deserialize)]
pub struct Alert {
    pub target_id: String,
    pub key: String,
    pub severity: AlertSeverity,
    pub message: String,
    pub device_uptime_ms: u64,
}
```

**Envelope integration (additive tags):**

```rust
pub enum SimulatorEvent {           // → `DeviceEvent` with the gestura-sdk move (decision §10.2; wire-neutral, deprecated aliases kept one release)
    Gesture(..), Battery(..), StateSnapshot(..), Ack(..),      // v0.3.0
    IntentResult(IntentResult),                                  // v0.4 — target → host
    Telemetry(Telemetry),                                        // v0.4 — target → host
    Alert(Alert),                                                // v0.4 — target → host
    Manifest(Manifest),                                          // v0.4 — target → host (in-process / MCP / socket transports)
    ManifestRef(ManifestRef),                                    // v0.4 — target → host (BLE: the ≤512 B self-description)
}
pub enum SimulatorCommand {
    Haptic(..),                                                  // v0.3.0
    Intent(Intent),                                              // v0.4 — host → target
}
```

JSON examples (wire):

```json
{"protocol_version":"0.4.0","message_kind":"command","message_id":"…","sequence":12,"timestamp_ms":1758744000123,
 "payload":{"command_kind":"intent","command":{
   "id":"5b1d…","action":"vehicle.exhaust.cutouts.toggle","params":{},
   "source":{"modality":"gesture","device_id":"ring:E3B7…","ring_trust":"bonded",
             "evidence":{"kind":"gesture","gesture":{"gesture_kind":"double_tap"},"confidence":0.94,"device_uptime_ms":881234}},
   "context":{"profile":"nova","target_id":"vehicle:nova-1964","pending_ref":null,"session_id":null},
   "confidence":0.86,"issued_at_ms":1758744000120,"ttl_ms":2000}}}
```

```json
{"protocol_version":"0.4.0","message_kind":"event","message_id":"…","sequence":12,"timestamp_ms":4412,
 "payload":{"event_kind":"intent_result","event":{
   "intent_id":"5b1d…","status":"ok","reason":null,"feedback":{"pattern_kind":"confirm"},"data":{"cutouts":"open"}}}}
```

## 4. Core vocabulary (namespace `core.*`)

Fixed, so apps interoperate before anyone writes a binding. It preserves the v0.3.0 action labels one-to-one; the SDK's `default_action()` table becomes the default `core.*` binding:

| Gesture | Intent | v0.3.0 label |
|---|---|---|
| tap | `core.confirm` | confirm |
| double_tap | `core.execute` | execute |
| hold | `core.select` | select |
| swipe left / right | `core.previous` / `core.next` | previous / next |
| rotate cw / ccw | `core.increase` / `core.decrease` | increase / decrease |
| (simulator slide up/down) | `core.scroll_up` / `core.scroll_down` | scroll_up / scroll_down |
| (deferred: shake) | `core.dismiss` | dismiss |

Also core: `core.cancel`, `assistant.listen` (push-to-talk), `assistant.stop`.

## 5. Binding profiles (data)

```json
{ "profile": "nova", "version": 1,
  "when": { "target_connected": "vehicle:nova-1964" },
  "bindings": [
    { "gesture": "double_tap",  "intent": "vehicle.exhaust.cutouts.toggle" },
    { "gesture": "swipe_right", "intent": "vehicle.overdrive.engage" },
    { "gesture": "swipe_left",  "intent": "vehicle.overdrive.disengage" },
    { "gesture": "hold",        "intent": "assistant.listen" },
    { "gesture": "rotate_cw",   "intent": "core.increase", "params": { "what": "volume" } } ] }
```

Resolution order for a gesture: (1) a `pending_ref` is open → `core.confirm`/`core.cancel` against it (tap = confirm, swipe_left = cancel) regardless of profile; (2) the active target profile; (3) the app profile; (4) `core.*` defaults. Gesture keys are the canonical labels from `gesture_label()`. Profiles are validated against the manifest of their target at load: an intent the target does not list is a profile error, not a runtime surprise.

## 6. Router contract (host)

1. **Mint**: gesture/utterance → `Intent` (evidence, `confidence = evidence × mapping`, `ttl_ms` from the action's `max_ttl_ms`).
2. **Resolve**: `context.target_id` or the profile's target; unknown → `Unroutable`.
3. **Authorize** (host side, in addition to the target's own check): `ring_trust` ≥ `min_trust` on the trust ladder (`revoked` never passes), safety-class policy (§7), rate limit per action.
4. **Dispatch** over the target's transport: in-process call, MCP `tools/call`, A2A task, or `SimulatorCommand::Intent` on a BLE node.
5. **Await** `IntentResult` (timeout → `Failed{reason:"timeout"}`).
6. **Feedback**: `Ok → confirm`, `NeedsConfirmation → double_tick`, `Denied|Failed|Expired|Unroutable → error`; alerts by severity: `info → tick`, `warning → double_tick`, `critical → error` (repeat ×2). Targets may suggest `feedback`; the router has the last word (it owns the ring connection).
7. **Observe**: emit `intent.minted / routed / result` lifecycle events for logs and UI.

The confirmation loop: voice "engage overdrive" → intent → target answers `NeedsConfirmation` (motion class) → ring double-ticks → tap mints `core.confirm{pending_ref}` → router re-dispatches the original intent with `context.pending_ref` set → `Ok` → confirm haptic.

## 7. Safety classes and policy

| Class | Examples | Host policy | Target policy (never relies on host) |
|---|---|---|---|
| `info` | read telemetry, "how hot is she running" | none | none |
| `comfort` | cutouts, volume, lights | ring `bonded` on an encrypted link | trust check, TTL |
| `motion` | overdrive engage/disengage, ignition inhibit, engine cut-off | `bonded` + fresh (`ttl_ms` ≤ 2000) + rate limit + confirmation for voice-originated | trust, TTL, **vehicle-state interlocks** (e.g. cut-off only when stationary), physical fallback, loss-of-link = do nothing |

The engine cut-off is the one action where a false positive is dangerous rather than annoying; its manifest entry MUST declare an interlock (`requires: ["vehicle.stationary"]`) and the node must refuse otherwise. "Ring as key" is stronger than passive proximity here: unlock/arm requires an active gesture (user presence), not radio range.

## 8. New device class: non-ring targets over BLE

BLE nodes (the car node) expose a **Target service** under the same firmware-minted base with a new ordinal block — allocation to be done jointly exactly like BC–C3 (firmware lane mints, platform mirrors, Brandon ratifies). Proposed roles (ordinals TBD, shown as `xx`):

| Role | Props | Payload |
|---|---|---|
| Target service | — | advertised; lets a scanner tell a node from a ring |
| Manifest ref | read | `ProtocolEnvelope<SimulatorEvent::ManifestRef>` — always fits one ATT read (an ATT characteristic value is capped at 512 B, so a long read alone can never carry a 1–4 KB manifest) |
| Manifest control point | write | `[chunk_index: u16 LE]` — selects the chunk the next Manifest-chunk read returns (chunk 0 by default after connect) |
| Manifest chunk | read | `[chunk_index: u16 LE][chunk_count: u16 LE][payload ≤ 508 B]` — slices of the UTF-8 JSON of the bare `Manifest` value (not enveloped, to save bytes); the host concatenates and verifies `sha256` against the ref |
| Intent | write (long write) | `ProtocolEnvelope<SimulatorCommand::Intent>` |
| Result | notify **+ indicate** | `intent_result` envelopes; hosts subscribe to **indications** for targets that declare any `motion` action, so the node learns when a result was not delivered and re-sends once (then raises an `alert`); gap detection on the host uses the envelope `sequence` — no new field (decision §10.3) |
| Alert / Telemetry | notify | envelopes (`alert`, `telemetry`) |
| State | read + notify | node `DeviceStateSnapshot` (trust, degraded modes) — same shape as the ring's |

Manifest fetch (decision §10.4): connect → read Manifest ref → if the host's cache or the `gestura-sdk` manifest registry holds `(target_id, manifest_version, sha256)`, use it and never touch the chunk characteristics; otherwise walk the chunks (`size / 508` reads, ~2–8 for today's manifests), verify the hash, cache. A hash mismatch is a `ManifestRef` error, not a silent partial manifest.

Trust for a node is between the **phone/host and the node** (bonding), independent of the ring's trust; an intent carries `ring_trust` as evidence so the node can require a bonded ring behind a bonded host.

## 9. Firmware-lane cross-check items (the ring)

Gating items **9.1 and 9.5 were verified by the platform lane on 2026-09-25 against firmware `d98e63c`** (sources tarred from Brandon's checkout; read-only, no firmware edits) and Brandon ratified on that evidence:

- **9.1 verified.** `src/ble/gatt_gestura.c::haptic_write` bounds-checks long-write assembly (oversize → ATT `INVALID_OFFSET`), then `wire_json_decode_haptic` keys on `pattern_kind`; any payload that does not decode — an `intent` command has no `pattern_kind` — returns `-EINVAL` and the ring emits `ack{status:"error", reason:"payload did not decode as a haptic command"}` + ATT `VALUE_NOT_ALLOWED`, echoing `sequence` when present. Covered by `conformance/vectors/haptic.scenario` lines 4 and 7 → `haptic.expected` lines 9 and 13; `device_core/core.c::gdc_decode_haptic` mirrors the path (what the simulator's CI replays). Ring gesture envelopes remain v0.3.0; the host codec (`gestura-protocol`) does not gate on `protocol_version`.
- **9.5 verified.** Firmware emits no string labels: the wire is the typed shape (`gesture_kind` + `direction`), the conformance vectors use it, and the SDK derives `swipe_left`/`rotate_cw`… from those fields, so labels cannot diverge. Only comments spell anything (`gatt_gestura.h` mask-bit comment uses `swipe_l`/`swipe_r`; `device_core` header uses `swipe_left`/`swipe_right` for touch codes) — cosmetic.

9.2–9.4, 9.6 and 9.7 are post-fab proposals recorded so the board and power budget don't preclude them.

1. **No ring change is required for v0.4 itself.** Confirm the ring keeps emitting v0.3.0 gesture envelopes and that unknown `event_kind`/`command_kind` tags (if a v0.4 host ever writes one to the ring by mistake) are rejected with `ack{status:error}` rather than crashing the parser.
2. **Device-class UUID block** for targets (§8): firmware lane mints from the `E3B742D4-…-B9xx` base (next free ordinals after C3), as the ring's were.
3. **Two centrals or alternation?** `CONFIG_BT_MAX_CONN=1` plus trust-reset-on-disconnect forces phone-as-hub for the Nova. Direct ring→node (no phone) needs either `BT_MAX_CONN=2` with per-connection trust, or an explicit "handover" where the phone drops and the node connects. Not needed for the demo; recorded so the board and power budget don't preclude it.
4. **HID suppression should be session-scoped**: `on_disconnected` resets trust but not the HID-enable byte, so a crashed host strands the ring's standalone remote mode. Proposal: firmware restores HID on disconnect; hosts keep the release write as belt-and-braces (SDK already does since 0.3.1).
5. **`gesture_label` vocabulary** (`tap`, `double_tap`, `hold`, `swipe_left`, `swipe_right`, `rotate_cw`, `rotate_ccw`) — confirm firmware uses the same labels anywhere it logs/exports gestures (conformance vectors), so bindings and logs read the same.
6. **C SDK for targets**: with `device_core` opened, `wire_json.c` + `semantic.c` become the basis of a target-side C library (`gestura-target-c`: manifest, intent parse, result/alert/telemetry emit). Cross-check: are those files free of Zephyr dependencies beyond the `tests/stubs` shim? (The simulator's `build.rs` already compiles them host-side, which suggests yes.)
7. **Hardening (found during the 9.1 verification, post-fab):** `wire_json_decode_haptic` never inspects `command_kind` — it accepts any JSON that contains a `pattern_kind` key anywhere. A host that mistakenly wrote an intent whose *params* carried a `pattern_kind` to the haptic characteristic would fire a haptic. No host does this (the SDK never writes intents to the ring); proposal: check `command_kind == "haptic"` before looking for `pattern_kind`, and add a conformance vector for a `command_kind:"intent"` write → error ack.

## 10. Open questions for Brandon — ANSWERED 2026-09-25

Brandon's selections (structured Q&A, verbatim option labels):

1. Namespaces `core.*`, `assistant.*`, `vehicle.*`, `media.*`, `home.*` as the initial reserved set? — **"Yes, that set"**. Everything outside the reserved set is vendor space (`<vendor>.*`); adding a reserved namespace later is a minor version bump.
2. `SimulatorEvent`/`SimulatorCommand` → `DeviceEvent`/`DeviceCommand`? — **"Rename with the gestura-sdk move"**: the crate changes repos anyway, so every consumer touches its imports once; `#[deprecated]` type aliases for the old names are kept for one release. Serde tags unchanged.
3. `IntentResult` for `motion` actions indicated rather than notified? — **"Indicate for motion results"**: Result characteristic offers notify + indicate; hosts subscribe to indications for targets with any `motion` action; gap detection via the envelope `sequence` (§8).
4. Manifest transport? — **"ManifestRef + chunk fallback"**: ≤512 B `ManifestRef` (id, version, sha256, size) read first; the full manifest comes from the host cache / `gestura-sdk` registry, with the chunked read only when the hash is unknown (§8).
5. First target after the in-app tool-confirmation binding? — **"Gestura.app in-process target first"** (not the simulated Nova node): prove the router with a desktop target before anything vehicle-shaped. The simulated Nova node moves to the step after it (§11).
6. Ratification — first **"Hold for firmware cross-check"**, then, after the platform lane verified §9.1 and §9.5 against the firmware source and golden vectors in the same session (evidence in §9), **"Ratify v0.4 now"** (2026-09-25). The `command_kind` hardening is recorded as §9.7 (post-fab).

## 11. Landing plan (ratified 2026-09-25; order per Brandon's §10.5)

1. `gestura-sdk` repo bootstrapped (decision taken 2026-09-24): `gestura-protocol` moves, the `DeviceEvent`/`DeviceCommand` rename lands with the move (deprecated aliases for one release), v0.4 types added behind a `SHARED_PROTOCOL_VERSION` bump, JSON Schema generated for `Intent`/`IntentResult`/`Manifest`/`ManifestRef`, conformance vectors added. The registry of known manifests (`(target_id, version, sha256)` → manifest) lives here too.
2. `gestura-intent` crate: core vocabulary, profile loader/validator, resolver, policy, result→haptic — pure, WASM-clean, exported to TS/Python.
3. Gestura.app: the tool-confirmation binding (tap/swipe-left) as the first live consumer, then the **first in-process target** (a desktop `app:*` target such as media/volume or window focus — exact target to be picked with Brandon), driven by the real ring or the simulator over the Tauri passthrough that landed 2026-09-25 (#37).
4. Simulator: simulated Nova target (`vehicle:sim`) + `Intent` handling behind the socket and BLE projections (incl. the Target service of §8) — so the phone app is built against it before any car board exists.
5. Nova phone app (Tauri 2 mobile) against the simulated node; car-node board after the MCU decision.
6. Firmware (post-fab): items 9.2–9.4 and 9.6 as separate proposals.
