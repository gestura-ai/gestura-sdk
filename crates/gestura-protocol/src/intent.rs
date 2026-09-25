//! SSP v0.4 intent layer — ratified 2026-09-25 (`docs/ssp-v0.4-intent-layer.md`).
//!
//! The ring stays a gesture-in / haptic-out device and knows nothing of this
//! module. *Hosts* (Gestura.app, the Nova phone app) mint [`Intent`]s from
//! ring gestures, voice and UI; *targets* (in-app handlers, MCP tools, BLE
//! nodes such as a car) describe themselves with a [`Manifest`], execute
//! intents and answer with an [`IntentResult`], and stream [`Telemetry`] and
//! [`Alert`]s back. All of it rides the v0.3.0 [`ProtocolEnvelope`] as new
//! `event_kind` / `command_kind` tags, so v0.3 peers never see it.
//!
//! Serde shapes are the wire; `schemas/*.schema.json` are generated from
//! these types (feature `schema`) and `conformance/v0.4/` holds golden
//! envelopes that the tests round-trip byte for byte.

use serde::{Deserialize, Serialize};

use crate::{SemanticGesture, SemanticHapticPattern, TrustState};

/// Namespaced action verb: `<namespace>.<path>`, lowercase, dot-separated
/// (`[a-z0-9_]+(\.[a-z0-9_]+)+`), e.g. `core.confirm`,
/// `vehicle.exhaust.cutouts.toggle`. See [`is_valid_action_id`].
pub type ActionId = String;

/// Reserved intent namespaces (decision §10.1, 2026-09-25). Anything else is
/// vendor space (`<vendor>.*`); adding a reserved namespace is a minor
/// protocol version bump.
pub mod namespaces {
    /// Device-independent defaults every host understands (§4).
    pub const CORE: &str = "core";
    /// The assistant itself (push-to-talk, stop).
    pub const ASSISTANT: &str = "assistant";
    /// Vehicles (the '64 Nova car node is the first).
    pub const VEHICLE: &str = "vehicle";
    /// Media playback and volume.
    pub const MEDIA: &str = "media";
    /// Home automation.
    pub const HOME: &str = "home";
    /// All reserved namespaces, in ratification order.
    pub const RESERVED: [&str; 5] = [CORE, ASSISTANT, VEHICLE, MEDIA, HOME];
}

/// Core vocabulary (§4): fixed so apps interoperate before anyone writes a
/// binding. Preserves the v0.3.0 action labels one-to-one — the SDK's
/// [`crate::default_action`] table is the default `core.*` binding
/// (see [`default_core_intent`]).
pub mod core {
    pub const CONFIRM: &str = "core.confirm";
    pub const EXECUTE: &str = "core.execute";
    pub const SELECT: &str = "core.select";
    pub const PREVIOUS: &str = "core.previous";
    pub const NEXT: &str = "core.next";
    pub const INCREASE: &str = "core.increase";
    pub const DECREASE: &str = "core.decrease";
    pub const SCROLL_UP: &str = "core.scroll_up";
    pub const SCROLL_DOWN: &str = "core.scroll_down";
    pub const DISMISS: &str = "core.dismiss";
    pub const CANCEL: &str = "core.cancel";
    /// Every `core.*` intent, for validators and UIs.
    pub const ALL: [&str; 11] = [
        CONFIRM,
        EXECUTE,
        SELECT,
        PREVIOUS,
        NEXT,
        INCREASE,
        DECREASE,
        SCROLL_UP,
        SCROLL_DOWN,
        DISMISS,
        CANCEL,
    ];
}

/// Assistant vocabulary (§4): the smallest possible in-process target.
pub mod assistant {
    /// Push-to-talk: start listening.
    pub const LISTEN: &str = "assistant.listen";
    /// Stop listening / speaking / the current action.
    pub const STOP: &str = "assistant.stop";
    pub const ALL: [&str; 2] = [LISTEN, STOP];
}

/// Whether `action` is a well-formed [`ActionId`]: at least two lowercase
/// `[a-z0-9_]` segments joined by single dots.
pub fn is_valid_action_id(action: &str) -> bool {
    let mut segments = 0;
    for segment in action.split('.') {
        if segment.is_empty()
            || !segment
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            return false;
        }
        segments += 1;
    }
    segments >= 2
}

/// The namespace (first segment) of an action id, if it is well-formed.
pub fn action_namespace(action: &str) -> Option<&str> {
    if is_valid_action_id(action) {
        action.split('.').next()
    } else {
        None
    }
}

/// Whether an action id lives in one of the [`namespaces::RESERVED`] set.
pub fn is_reserved_action(action: &str) -> bool {
    action_namespace(action).is_some_and(|ns| namespaces::RESERVED.contains(&ns))
}

/// The default `core.*` intent for a gesture: [`crate::default_action`]
/// prefixed with `core.`, so the v0.3.0 label and the v0.4 intent can never
/// disagree. `None` only for gestures the table cannot map.
pub fn default_core_intent(gesture: &SemanticGesture) -> Option<&'static str> {
    let (label, _) = crate::default_action(gesture);
    core::ALL
        .iter()
        .copied()
        .find(|intent| intent.strip_prefix("core.") == Some(label))
}

/// How the user expressed the intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Modality {
    Gesture,
    Voice,
    Chat,
    Ui,
    Agent,
}

/// What produced the intent — typed, so a target can apply its own policy
/// (e.g. require a gesture, not an agent decision, for a `motion` action).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IntentEvidence {
    /// The ring gesture that produced this intent (typed, not a label).
    Gesture {
        gesture: SemanticGesture,
        confidence: f32,
        /// Ring uptime at the gesture (the gesture envelope's `timestamp_ms`).
        device_uptime_ms: u64,
    },
    /// Recognised speech or typed text.
    Utterance { text: String, confidence: f32 },
    /// A UI control.
    Ui { control: String },
    /// An agent decision.
    Agent { agent_id: String },
}

/// Provenance of an intent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct IntentSource {
    pub modality: Modality,
    /// Ring / phone / app instance that minted the intent.
    pub device_id: String,
    pub evidence: IntentEvidence,
    /// Trust the minting host observed for the ring at mint time (a REAL
    /// ring reports only `discovered` / `bonded` / `revoked`).
    #[serde(default)]
    pub ring_trust: Option<TrustState>,
}

/// Routing context of an intent.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct IntentContext {
    /// Active binding profile that produced this intent, if any.
    #[serde(default)]
    pub profile: Option<String>,
    /// Requested target; `None` lets the router resolve.
    #[serde(default)]
    pub target_id: Option<String>,
    /// For confirmations/cancellations: the intent or prompt being answered.
    #[serde(default)]
    pub pending_ref: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
}

/// What the user wants, independent of how they said it (§2). Carried as
/// `DeviceCommand::Intent` (`command_kind: "intent"`) host → target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Intent {
    /// uuid v4.
    pub id: String,
    pub action: ActionId,
    #[serde(default)]
    pub params: serde_json::Map<String, serde_json::Value>,
    pub source: IntentSource,
    #[serde(default)]
    pub context: IntentContext,
    /// Combined confidence (evidence × mapping), 0–1.
    pub confidence: f32,
    /// Host wall-clock ms at mint (the envelope timestamp is the transport's).
    pub issued_at_ms: u64,
    /// Validity window; a target MUST refuse an intent older than this.
    pub ttl_ms: u32,
}

impl Intent {
    /// Whether the intent has outlived its `ttl_ms` at host time `now_ms`.
    pub fn is_expired_at(&self, now_ms: u64) -> bool {
        now_ms.saturating_sub(self.issued_at_ms) > u64::from(self.ttl_ms)
    }
}

/// Outcome of an intent (§2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum IntentStatus {
    Ok,
    Denied,
    Failed,
    /// The target wants an explicit `core.confirm` with `pending_ref` set to
    /// this intent's id before it acts (the confirmation loop, §6).
    NeedsConfirmation,
    Unroutable,
    Expired,
}

/// What happened (§2). Carried as `DeviceEvent::IntentResult`
/// (`event_kind: "intent_result"`) target → host; correlates by `intent_id`.
/// Gap detection on lossy transports uses the envelope `sequence`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct IntentResult {
    pub intent_id: String,
    pub status: IntentStatus,
    #[serde(default)]
    pub reason: Option<String>,
    /// Haptic the router should play; targets MAY suggest, the router
    /// decides (it owns the ring connection).
    #[serde(default)]
    pub feedback: Option<SemanticHapticPattern>,
    #[serde(default)]
    pub data: Option<serde_json::Value>,
}

impl IntentResult {
    /// A bare `Ok` result for `intent_id`.
    pub fn ok(intent_id: impl Into<String>) -> Self {
        Self {
            intent_id: intent_id.into(),
            status: IntentStatus::Ok,
            reason: None,
            feedback: None,
            data: None,
        }
    }

    /// A non-`Ok` result with a reason.
    pub fn with_status(
        intent_id: impl Into<String>,
        status: IntentStatus,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            intent_id: intent_id.into(),
            status,
            reason: Some(reason.into()),
            feedback: None,
            data: None,
        }
    }
}

/// Safety class of an action (§7): drives trust, TTL and interlock policy on
/// both the host and the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SafetyClass {
    /// Read telemetry, "how hot is she running".
    Info,
    /// Cutouts, volume, lights.
    Comfort,
    /// Overdrive, ignition inhibit, engine cut-off — a false positive is
    /// dangerous, not annoying.
    Motion,
}

/// One action a target accepts (§2 Manifest).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ActionSpec {
    pub action: ActionId,
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// JSON Schema for `params` (draft 2020-12 subset: object / number /
    /// string / boolean / enum).
    #[serde(default = "empty_object_schema")]
    pub params_schema: serde_json::Value,
    pub safety: SafetyClass,
    /// Minimum ring trust the TARGET requires (it enforces this itself).
    pub min_trust: TrustState,
    /// Max age the target accepts; the router clamps `ttl_ms` to this.
    pub max_ttl_ms: u32,
    /// Interlocks the target evaluates before acting (e.g.
    /// `vehicle.stationary` for an engine cut-off); names are target-defined.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
}

fn empty_object_schema() -> serde_json::Value {
    serde_json::json!({ "type": "object" })
}

/// A telemetry key a target emits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TelemetrySpec {
    pub key: String,
    pub unit: String,
    #[serde(default)]
    pub description: String,
}

/// Severity of an alert; the router maps it to a haptic (§6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum AlertSeverity {
    Info,
    Warning,
    Critical,
}

/// An alert key a target can raise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct AlertSpec {
    pub key: String,
    pub severity: AlertSeverity,
    #[serde(default)]
    pub description: String,
}

/// A target's self-description (§2). Doubles as an LLM tool schema. Carried
/// as `DeviceEvent::Manifest` (`event_kind: "manifest"`) on in-process, MCP
/// and socket transports; BLE nodes expose a [`ManifestRef`] instead (§8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Manifest {
    /// e.g. `vehicle:nova-1964`, `app:gestura.assistant`.
    pub target_id: String,
    /// `vehicle` | `app` | `mcp` | `agent` | …
    pub class: String,
    pub name: String,
    /// Protocol version the target speaks (`0.4.0`).
    pub protocol_version: String,
    /// Monotonic per target; a `ManifestRef` points at one of these.
    #[serde(default = "one")]
    pub manifest_version: u32,
    pub actions: Vec<ActionSpec>,
    #[serde(default)]
    pub telemetry: Vec<TelemetrySpec>,
    #[serde(default)]
    pub alerts: Vec<AlertSpec>,
}

fn one() -> u32 {
    1
}

impl Manifest {
    /// The action spec for `action`, if this target lists it.
    pub fn action(&self, action: &str) -> Option<&ActionSpec> {
        self.actions.iter().find(|spec| spec.action == action)
    }

    /// Whether any action is `motion` class — hosts subscribe to BLE result
    /// *indications* for such targets (decision §10.3).
    pub fn has_motion_actions(&self) -> bool {
        self.actions
            .iter()
            .any(|spec| spec.safety == SafetyClass::Motion)
    }

    /// The canonical bytes a [`ManifestRef::sha256`] is computed over: the
    /// compact JSON of this value.
    pub fn canonical_json(&self) -> String {
        serde_json::to_string(self).expect("Manifest serializes")
    }
}

/// Small, fixed-size pointer to a manifest (decision §10.4), so a BLE node can
/// describe itself inside one ATT read (≤ 512 B) and the host can decide
/// whether it already holds the full manifest (cache / registry) before
/// falling back to the chunked read. Carried as `DeviceEvent::ManifestRef`
/// (`event_kind: "manifest_ref"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ManifestRef {
    pub target_id: String,
    pub manifest_version: u32,
    /// SHA-256 of [`Manifest::canonical_json`], lowercase hex.
    pub sha256: String,
    /// Byte length of that JSON — lets the host size the chunk fetch.
    pub size: u32,
}

#[cfg(feature = "hash")]
impl ManifestRef {
    /// The reference a node advertises for `manifest`: SHA-256 (lowercase
    /// hex) and byte length of [`Manifest::canonical_json`].
    pub fn for_manifest(manifest: &Manifest) -> Self {
        use sha2::Digest as _;
        let json = manifest.canonical_json();
        let digest = sha2::Sha256::digest(json.as_bytes());
        Self {
            target_id: manifest.target_id.clone(),
            manifest_version: manifest.manifest_version,
            sha256: hex_lower(&digest),
            size: u32::try_from(json.len()).unwrap_or(u32::MAX),
        }
    }

    /// Whether `manifest` is the one this reference points at (id, version,
    /// hash and size all agree). A mismatch is a `ManifestRef` error on the
    /// host, never a silently partial manifest.
    pub fn verify(&self, manifest: &Manifest) -> bool {
        *self == Self::for_manifest(manifest)
    }
}

#[cfg(feature = "hash")]
fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[usize::from(b >> 4)] as char);
        out.push(HEX[usize::from(b & 0x0f)] as char);
    }
    out
}

/// Telemetry sample(s) from a target. Carried as `DeviceEvent::Telemetry`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Telemetry {
    pub target_id: String,
    /// key → number / string / bool, keys declared in the manifest.
    pub values: serde_json::Map<String, serde_json::Value>,
    pub device_uptime_ms: u64,
}

/// An alert from a target. Carried as `DeviceEvent::Alert`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Alert {
    pub target_id: String,
    pub key: String,
    pub severity: AlertSeverity,
    pub message: String,
    pub device_uptime_ms: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SemanticRotateDirection, SemanticSwipeDirection};

    #[test]
    fn action_ids_are_validated_and_namespaced() {
        assert!(is_valid_action_id("core.confirm"));
        assert!(is_valid_action_id("vehicle.exhaust.cutouts.toggle"));
        assert!(is_valid_action_id("acme.thing_2.do"));
        for bad in [
            "core",
            "Core.confirm",
            "core..confirm",
            ".core",
            "core.",
            "core confirm",
            "",
        ] {
            assert!(!is_valid_action_id(bad), "{bad:?} must be rejected");
        }
        assert_eq!(
            action_namespace("vehicle.overdrive.engage"),
            Some("vehicle")
        );
        assert!(is_reserved_action("home.lights.off"));
        assert!(!is_reserved_action("acme.lights.off"));
        assert!(!is_reserved_action("nope"));
    }

    #[test]
    fn core_vocabulary_is_well_formed_and_matches_the_default_action_table() {
        for intent in core::ALL.iter().chain(assistant::ALL.iter()) {
            assert!(is_valid_action_id(intent), "{intent}");
            assert!(is_reserved_action(intent), "{intent}");
        }
        assert_eq!(
            default_core_intent(&SemanticGesture::Tap),
            Some(core::CONFIRM)
        );
        assert_eq!(
            default_core_intent(&SemanticGesture::DoubleTap),
            Some(core::EXECUTE)
        );
        assert_eq!(
            default_core_intent(&SemanticGesture::Hold { duration_ms: 700 }),
            Some(core::SELECT)
        );
        assert_eq!(
            default_core_intent(&SemanticGesture::Swipe {
                direction: SemanticSwipeDirection::Left
            }),
            Some(core::PREVIOUS)
        );
        assert_eq!(
            default_core_intent(&SemanticGesture::Rotate {
                direction: SemanticRotateDirection::Ccw
            }),
            Some(core::DECREASE)
        );
        // Every gesture the table maps has a core intent with the same name.
        for gesture in [
            SemanticGesture::Tap,
            SemanticGesture::DoubleTap,
            SemanticGesture::Hold { duration_ms: 1 },
            SemanticGesture::Swipe {
                direction: SemanticSwipeDirection::Right,
            },
            SemanticGesture::Rotate {
                direction: SemanticRotateDirection::Cw,
            },
            SemanticGesture::Slide {
                direction: crate::SemanticSlideDirection::Up,
            },
            SemanticGesture::Tilt {
                angle_degrees: -12.0,
            },
        ] {
            let (label, _) = crate::default_action(&gesture);
            let expected = format!("core.{label}");
            assert_eq!(default_core_intent(&gesture), Some(expected.as_str()));
        }
    }

    #[test]
    fn intent_expiry_uses_ttl_from_issue_time() {
        let intent = Intent {
            id: "5b1d".into(),
            action: core::CONFIRM.into(),
            params: Default::default(),
            source: IntentSource {
                modality: Modality::Gesture,
                device_id: "ring:E3B7".into(),
                evidence: IntentEvidence::Gesture {
                    gesture: SemanticGesture::Tap,
                    confidence: 0.94,
                    device_uptime_ms: 881234,
                },
                ring_trust: Some(TrustState::Bonded),
            },
            context: IntentContext::default(),
            confidence: 0.86,
            issued_at_ms: 1_000,
            ttl_ms: 2_000,
        };
        assert!(!intent.is_expired_at(500)); // clock skew: never negative
        assert!(!intent.is_expired_at(3_000));
        assert!(intent.is_expired_at(3_001));
    }

    #[test]
    fn manifest_helpers_and_defaults() {
        let json = serde_json::json!({
            "target_id": "vehicle:nova-1964", "class": "vehicle", "name": "'64 Nova",
            "protocol_version": "0.4.0",
            "actions": [
                { "action": "vehicle.engine.cutoff", "title": "Engine cut-off",
                  "safety": "motion", "min_trust": "bonded", "max_ttl_ms": 2000,
                  "requires": ["vehicle.stationary"] },
                { "action": "vehicle.exhaust.cutouts.toggle", "title": "Cutouts",
                  "safety": "comfort", "min_trust": "bonded", "max_ttl_ms": 5000 }
            ]
        });
        let manifest: Manifest = serde_json::from_value(json).unwrap();
        assert_eq!(manifest.manifest_version, 1);
        assert!(manifest.telemetry.is_empty() && manifest.alerts.is_empty());
        assert!(manifest.has_motion_actions());
        let cutoff = manifest.action("vehicle.engine.cutoff").unwrap();
        assert_eq!(cutoff.requires, vec!["vehicle.stationary".to_string()]);
        assert_eq!(
            cutoff.params_schema,
            serde_json::json!({ "type": "object" })
        );
        assert_eq!(cutoff.description, "");
        assert!(manifest.action("vehicle.nope").is_none());
        // Canonical JSON is stable and compact (what a ManifestRef hashes).
        let again: Manifest = serde_json::from_str(&manifest.canonical_json()).unwrap();
        assert_eq!(again, manifest);
        assert!(!manifest.canonical_json().contains('\n'));
    }

    #[cfg(feature = "hash")]
    #[test]
    fn manifest_ref_hashes_canonical_json() {
        let manifest: Manifest = serde_json::from_value(serde_json::json!({
            "target_id": "app:test", "class": "app", "name": "t", "protocol_version": "0.4.0",
            "actions": []
        }))
        .unwrap();
        let reference = ManifestRef::for_manifest(&manifest);
        assert_eq!(reference.target_id, "app:test");
        assert_eq!(reference.manifest_version, 1);
        assert_eq!(reference.sha256.len(), 64);
        assert!(
            reference
                .sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        assert_eq!(reference.size as usize, manifest.canonical_json().len());
        assert!(reference.verify(&manifest));
        let mut other = manifest.clone();
        other.name = "u".into();
        assert!(!reference.verify(&other));
        // Independent check against the sha2 crate directly.
        use sha2::Digest as _;
        let expect = sha2::Sha256::digest(manifest.canonical_json().as_bytes());
        assert_eq!(
            reference.sha256,
            expect
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
    }

    #[test]
    fn intent_result_constructors() {
        let ok = IntentResult::ok("a");
        assert_eq!(ok.status, IntentStatus::Ok);
        assert!(ok.reason.is_none() && ok.feedback.is_none() && ok.data.is_none());
        let denied = IntentResult::with_status("a", IntentStatus::Denied, "not bonded");
        assert_eq!(denied.reason.as_deref(), Some("not bonded"));
        let value = serde_json::to_value(&denied).unwrap();
        assert_eq!(value["status"], "denied");
        assert_eq!(value["feedback"], serde_json::Value::Null);
    }
}
