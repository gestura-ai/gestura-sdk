//! JSON Schema (draft 2020-12, via `schemars`) for the wire types — feature
//! `schema`. `schemas/*.schema.json` in the repo are generated from here
//! (`examples/gen-schemas.rs`) and drift-checked by
//! `tests/schemas_up_to_date.rs`. Adopters in other languages validate
//! against these instead of re-deriving the shapes.

use crate::intent::{Alert, Intent, IntentResult, Manifest, ManifestRef, Telemetry};
use crate::{DeviceCommand, DeviceEvent, ProtocolEnvelope};

fn pretty(schema: schemars::Schema) -> String {
    let mut json = serde_json::to_string_pretty(&schema).expect("schema serializes");
    json.push('\n');
    json
}

/// Every schema this crate publishes: `(file stem, pretty JSON)`.
pub fn all() -> Vec<(&'static str, String)> {
    vec![
        ("intent", pretty(schemars::schema_for!(Intent))),
        ("intent_result", pretty(schemars::schema_for!(IntentResult))),
        ("manifest", pretty(schemars::schema_for!(Manifest))),
        ("manifest_ref", pretty(schemars::schema_for!(ManifestRef))),
        ("telemetry", pretty(schemars::schema_for!(Telemetry))),
        ("alert", pretty(schemars::schema_for!(Alert))),
        // The full wire: anything that can arrive in an event or command
        // envelope, v0.3.0 ring messages included.
        (
            "device_event_envelope",
            pretty(schemars::schema_for!(ProtocolEnvelope<DeviceEvent>)),
        ),
        (
            "device_command_envelope",
            pretty(schemars::schema_for!(ProtocolEnvelope<DeviceCommand>)),
        ),
    ]
}
