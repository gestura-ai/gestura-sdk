//! Canonical v0.4 example values — the '64 Nova car node scenario from the
//! ratified design (§3, §5, §7) and the Gestura.app assistant target.
//!
//! They are the source of `conformance/v0.4/*.json` (written by
//! `examples/gen-vectors.rs`, checked by `tests/conformance_v04.rs`) and of
//! the registry's first entries, and they double as documentation: every
//! field is a real value a host or target would send. Deterministic on
//! purpose — fixed ids, sequences and timestamps — so the goldens are
//! byte-stable.

use crate::intent::{
    ActionSpec, Alert, AlertSeverity, AlertSpec, Intent, IntentContext, IntentEvidence,
    IntentResult, IntentSource, IntentStatus, Manifest, Modality, SafetyClass, Telemetry,
    TelemetrySpec, assistant, core,
};
use crate::{
    DeviceCommand, DeviceEvent, ProtocolEnvelope, ProtocolMessageKind, SHARED_PROTOCOL_VERSION,
    SemanticGesture, SemanticHapticPattern, TrustState,
};

/// Target id of the Nova car node.
pub const NOVA_TARGET_ID: &str = "vehicle:nova-1964";
/// Target id of the Gestura.app assistant (the first in-process target).
pub const ASSISTANT_TARGET_ID: &str = "app:gestura.assistant";

fn envelope<T>(
    kind: ProtocolMessageKind,
    id: &str,
    sequence: u64,
    ts: u64,
    payload: T,
) -> ProtocolEnvelope<T> {
    ProtocolEnvelope {
        protocol_version: SHARED_PROTOCOL_VERSION.to_string(),
        message_kind: kind,
        message_id: id.to_string(),
        sequence,
        timestamp_ms: ts,
        payload,
    }
}

/// Double-tap on a bonded ring under the `nova` profile → toggle the exhaust
/// cutouts (the worked example of §3).
pub fn nova_cutouts_intent() -> Intent {
    Intent {
        id: "5b1d0c1e-8a4f-4d0b-9e2c-1f5a6b7c8d9e".to_string(),
        action: "vehicle.exhaust.cutouts.toggle".to_string(),
        params: serde_json::Map::new(),
        source: IntentSource {
            modality: Modality::Gesture,
            device_id: "ring:E3B742D4".to_string(),
            evidence: IntentEvidence::Gesture {
                gesture: SemanticGesture::DoubleTap,
                confidence: 0.94,
                device_uptime_ms: 881_234,
            },
            ring_trust: Some(TrustState::Bonded),
        },
        context: IntentContext {
            profile: Some("nova".to_string()),
            target_id: Some(NOVA_TARGET_ID.to_string()),
            pending_ref: None,
            session_id: None,
        },
        confidence: 0.86,
        issued_at_ms: 1_758_744_000_120,
        ttl_ms: 2_000,
    }
}

/// The command envelope carrying [`nova_cutouts_intent`] (host → node).
pub fn nova_cutouts_intent_envelope() -> ProtocolEnvelope<DeviceCommand> {
    envelope(
        ProtocolMessageKind::Command,
        "host-0001",
        12,
        1_758_744_000_123,
        DeviceCommand::Intent(Box::new(nova_cutouts_intent())),
    )
}

/// The node's answer: cutouts opened, router should play `confirm`.
pub fn nova_cutouts_result_envelope() -> ProtocolEnvelope<DeviceEvent> {
    let mut result = IntentResult::ok(nova_cutouts_intent().id);
    result.feedback = Some(SemanticHapticPattern::Confirm);
    result.data = Some(serde_json::json!({ "cutouts": "open" }));
    envelope(
        ProtocolMessageKind::Event,
        "node-0007",
        12,
        4_412,
        DeviceEvent::IntentResult(result),
    )
}

/// A `motion` action answered with `needs_confirmation` (the confirmation
/// loop of §6): the host must re-dispatch with `pending_ref` after a tap.
pub fn nova_overdrive_needs_confirmation_envelope() -> ProtocolEnvelope<DeviceEvent> {
    let mut result = IntentResult::with_status(
        "7c2e4f60-1b3d-4a5e-8f90-a1b2c3d4e5f6",
        IntentStatus::NeedsConfirmation,
        "motion action from voice: tap to confirm",
    );
    result.feedback = Some(SemanticHapticPattern::DoubleTick);
    envelope(
        ProtocolMessageKind::Event,
        "node-0008",
        13,
        5_020,
        DeviceEvent::IntentResult(result),
    )
}

/// The Nova node's manifest: comfort and motion actions with the engine
/// cut-off interlock, one telemetry key, one critical alert.
pub fn nova_manifest() -> Manifest {
    Manifest {
        target_id: NOVA_TARGET_ID.to_string(),
        class: "vehicle".to_string(),
        name: "'64 Nova".to_string(),
        protocol_version: SHARED_PROTOCOL_VERSION.to_string(),
        manifest_version: 1,
        actions: vec![
            ActionSpec {
                action: "vehicle.exhaust.cutouts.toggle".to_string(),
                title: "Exhaust cutouts".to_string(),
                description: "Open or close the electric exhaust cutouts.".to_string(),
                params_schema: serde_json::json!({ "type": "object" }),
                safety: SafetyClass::Comfort,
                min_trust: TrustState::Bonded,
                max_ttl_ms: 5_000,
                requires: vec![],
            },
            ActionSpec {
                action: "vehicle.overdrive.engage".to_string(),
                title: "Engage overdrive".to_string(),
                description: String::new(),
                params_schema: serde_json::json!({ "type": "object" }),
                safety: SafetyClass::Motion,
                min_trust: TrustState::Bonded,
                max_ttl_ms: 2_000,
                requires: vec![],
            },
            ActionSpec {
                action: "vehicle.overdrive.disengage".to_string(),
                title: "Disengage overdrive".to_string(),
                description: String::new(),
                params_schema: serde_json::json!({ "type": "object" }),
                safety: SafetyClass::Motion,
                min_trust: TrustState::Bonded,
                max_ttl_ms: 2_000,
                requires: vec![],
            },
            ActionSpec {
                action: "vehicle.engine.cutoff".to_string(),
                title: "Engine cut-off".to_string(),
                description: "Kill the ignition. Refused unless the car is stationary.".to_string(),
                params_schema: serde_json::json!({ "type": "object" }),
                safety: SafetyClass::Motion,
                min_trust: TrustState::Bonded,
                max_ttl_ms: 2_000,
                requires: vec!["vehicle.stationary".to_string()],
            },
            ActionSpec {
                action: core::INCREASE.to_string(),
                title: "Volume up".to_string(),
                description: "Bound to rotate_cw under the nova profile.".to_string(),
                params_schema: serde_json::json!({
                    "type": "object",
                    "properties": { "what": { "type": "string", "enum": ["volume"] } }
                }),
                safety: SafetyClass::Comfort,
                min_trust: TrustState::Bonded,
                max_ttl_ms: 5_000,
                requires: vec![],
            },
        ],
        telemetry: vec![TelemetrySpec {
            key: "coolant_temp_c".to_string(),
            unit: "celsius".to_string(),
            description: "Coolant temperature at the thermostat housing.".to_string(),
        }],
        alerts: vec![AlertSpec {
            key: "oil_pressure_low".to_string(),
            severity: AlertSeverity::Critical,
            description: "Oil pressure below 10 psi at idle.".to_string(),
        }],
    }
}

/// [`nova_manifest`] as the event a socket/MCP transport would deliver.
pub fn nova_manifest_envelope() -> ProtocolEnvelope<DeviceEvent> {
    envelope(
        ProtocolMessageKind::Event,
        "node-0001",
        1,
        1_000,
        DeviceEvent::Manifest(nova_manifest()),
    )
}

/// What the Nova node's Manifest-ref characteristic reads (decision §10.4).
#[cfg(feature = "hash")]
pub fn nova_manifest_ref_envelope() -> ProtocolEnvelope<DeviceEvent> {
    envelope(
        ProtocolMessageKind::Event,
        "node-0002",
        2,
        1_001,
        DeviceEvent::ManifestRef(crate::intent::ManifestRef::for_manifest(&nova_manifest())),
    )
}

/// A telemetry sample from the node.
pub fn nova_telemetry_envelope() -> ProtocolEnvelope<DeviceEvent> {
    let mut values = serde_json::Map::new();
    values.insert("coolant_temp_c".to_string(), serde_json::json!(88.5));
    envelope(
        ProtocolMessageKind::Event,
        "node-0042",
        42,
        61_500,
        DeviceEvent::Telemetry(Telemetry {
            target_id: NOVA_TARGET_ID.to_string(),
            values,
            device_uptime_ms: 61_500,
        }),
    )
}

/// A critical alert from the node (router plays `error`, repeated).
pub fn nova_alert_envelope() -> ProtocolEnvelope<DeviceEvent> {
    envelope(
        ProtocolMessageKind::Event,
        "node-0043",
        43,
        62_000,
        DeviceEvent::Alert(Alert {
            target_id: NOVA_TARGET_ID.to_string(),
            key: "oil_pressure_low".to_string(),
            severity: AlertSeverity::Critical,
            message: "Oil pressure 7 psi".to_string(),
            device_uptime_ms: 62_000,
        }),
    )
}

/// The Gestura.app assistant as an in-process target: push-to-talk and stop
/// (the smallest first target — decision §10.5 puts an in-process target
/// before any vehicle-shaped one).
pub fn assistant_manifest() -> Manifest {
    Manifest {
        target_id: ASSISTANT_TARGET_ID.to_string(),
        class: "app".to_string(),
        name: "Gestura assistant".to_string(),
        protocol_version: SHARED_PROTOCOL_VERSION.to_string(),
        manifest_version: 1,
        actions: vec![
            ActionSpec {
                action: assistant::LISTEN.to_string(),
                title: "Listen".to_string(),
                description: "Push-to-talk: start listening for a voice request.".to_string(),
                params_schema: serde_json::json!({ "type": "object" }),
                safety: SafetyClass::Info,
                min_trust: TrustState::Bonded,
                max_ttl_ms: 2_000,
                requires: vec![],
            },
            ActionSpec {
                action: assistant::STOP.to_string(),
                title: "Stop".to_string(),
                description: "Stop listening, speaking or the current action.".to_string(),
                params_schema: serde_json::json!({ "type": "object" }),
                safety: SafetyClass::Info,
                min_trust: TrustState::Bonded,
                max_ttl_ms: 2_000,
                requires: vec![],
            },
        ],
        telemetry: vec![],
        alerts: vec![],
    }
}

/// Every golden vector of `conformance/v0.4/`: `(file stem, pretty JSON)`.
/// `manifest_ref` needs the `hash` feature (the reference is computed).
pub fn conformance_vectors() -> Vec<(&'static str, String)> {
    fn pretty<T: serde::Serialize>(value: &T) -> String {
        let mut json = serde_json::to_string_pretty(value).expect("serializes");
        json.push('\n');
        json
    }
    #[cfg_attr(not(feature = "hash"), allow(unused_mut))]
    let mut vectors = vec![
        ("intent_command", pretty(&nova_cutouts_intent_envelope())),
        ("intent_result_ok", pretty(&nova_cutouts_result_envelope())),
        (
            "intent_result_needs_confirmation",
            pretty(&nova_overdrive_needs_confirmation_envelope()),
        ),
        ("manifest", pretty(&nova_manifest_envelope())),
        ("telemetry", pretty(&nova_telemetry_envelope())),
        ("alert", pretty(&nova_alert_envelope())),
    ];
    #[cfg(feature = "hash")]
    vectors.push(("manifest_ref", pretty(&nova_manifest_ref_envelope())));
    vectors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_are_well_formed() {
        for manifest in [nova_manifest(), assistant_manifest()] {
            for spec in &manifest.actions {
                assert!(
                    crate::intent::is_valid_action_id(&spec.action),
                    "{}",
                    spec.action
                );
            }
            assert_eq!(manifest.protocol_version, SHARED_PROTOCOL_VERSION);
        }
        assert!(nova_manifest().has_motion_actions());
        assert!(!assistant_manifest().has_motion_actions());
        assert!(
            nova_manifest()
                .action("vehicle.engine.cutoff")
                .unwrap()
                .requires
                .contains(&"vehicle.stationary".to_string())
        );
        let intent = nova_cutouts_intent();
        assert!(nova_manifest().action(&intent.action).is_some());
    }

    #[test]
    fn envelopes_use_the_ratified_tags() {
        let cmd = serde_json::to_value(nova_cutouts_intent_envelope()).unwrap();
        assert_eq!(cmd["payload"]["command_kind"], "intent");
        assert_eq!(
            cmd["payload"]["command"]["source"]["evidence"]["kind"],
            "gesture"
        );
        assert_eq!(
            cmd["payload"]["command"]["source"]["evidence"]["gesture"]["gesture_kind"],
            "double_tap"
        );
        let res = serde_json::to_value(nova_cutouts_result_envelope()).unwrap();
        assert_eq!(res["payload"]["event_kind"], "intent_result");
        assert_eq!(res["payload"]["event"]["status"], "ok");
        assert_eq!(
            res["payload"]["event"]["feedback"]["pattern_kind"],
            "confirm"
        );
        assert_eq!(
            serde_json::to_value(nova_manifest_envelope()).unwrap()["payload"]["event_kind"],
            "manifest"
        );
        assert_eq!(
            serde_json::to_value(nova_telemetry_envelope()).unwrap()["payload"]["event_kind"],
            "telemetry"
        );
        assert_eq!(
            serde_json::to_value(nova_alert_envelope()).unwrap()["payload"]["event_kind"],
            "alert"
        );
        assert_eq!(
            serde_json::to_value(nova_overdrive_needs_confirmation_envelope()).unwrap()["payload"]
                ["event"]["status"],
            "needs_confirmation"
        );
    }

    #[cfg(feature = "hash")]
    #[test]
    fn manifest_ref_envelope_points_at_the_manifest() {
        let value = serde_json::to_value(nova_manifest_ref_envelope()).unwrap();
        assert_eq!(value["payload"]["event_kind"], "manifest_ref");
        match nova_manifest_ref_envelope().payload {
            DeviceEvent::ManifestRef(reference) => assert!(reference.verify(&nova_manifest())),
            other => panic!("unexpected {other:?}"),
        }
    }
}
