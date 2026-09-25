//! The checked-in `conformance/v0.4/*.json` are the wire truth for the v0.4
//! intent layer: each must be byte-identical to what the crate serializes
//! from `gestura_protocol::samples` (so a shape change cannot land without
//! updating the vectors) and must decode back into the typed envelope
//! through the same entry points hosts use.

use gestura_protocol::intent::ManifestRef;
use gestura_protocol::{
    DeviceCommand, DeviceEvent, ProtocolEnvelope, decode_event_envelope, samples,
};
use std::path::PathBuf;

/// Reads a text file with line endings normalised to LF: a checkout with
/// `core.autocrlf` (the Windows default; it broke CI #1) rewrites the
/// committed LF files, and the comparison is about JSON bytes, not the
/// platform newline. `.gitattributes` pins LF too; this is belt and braces.
fn read_lf(path: &std::path::Path) -> std::io::Result<String> {
    std::fs::read_to_string(path).map(|s| s.replace("\r\n", "\n"))
}

fn vectors_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance/v0.4")
}

/// Re-encodes exactly as the vectors were written. (Comparing through
/// `serde_json::Value` would widen the `f32` confidences to `f64` and fail.)
fn pretty<T: serde::Serialize>(value: &T) -> String {
    let mut json = serde_json::to_string_pretty(value).unwrap();
    json.push('\n');
    json
}

#[test]
fn every_vector_is_byte_identical_to_the_samples() {
    let expected = samples::conformance_vectors();
    assert_eq!(
        expected.len(),
        7,
        "add new vectors to samples::conformance_vectors"
    );
    for (name, json) in &expected {
        let path = vectors_dir().join(format!("{name}.json"));
        let on_disk = read_lf(&path).unwrap_or_else(|e| {
            panic!(
                "{}: {e} — run `cargo run -p gestura-protocol --features hash --example gen-vectors`",
                path.display()
            )
        });
        assert_eq!(
            &on_disk,
            json,
            "{} is stale — regenerate with gen-vectors",
            path.display()
        );
    }
    // No stray files either: every vector on disk is one the crate knows.
    let mut on_disk: Vec<String> = std::fs::read_dir(vectors_dir())
        .unwrap()
        .map(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .trim_end_matches(".json")
                .to_string()
        })
        .collect();
    on_disk.sort();
    let mut known: Vec<String> = expected.iter().map(|(n, _)| n.to_string()).collect();
    known.sort();
    assert_eq!(on_disk, known);
}

#[test]
fn vectors_decode_through_the_host_entry_points() {
    for (name, json) in samples::conformance_vectors() {
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            value["protocol_version"],
            gestura_protocol::SHARED_PROTOCOL_VERSION,
            "{name}"
        );
        match value["message_kind"].as_str().unwrap() {
            "command" => {
                let envelope: ProtocolEnvelope<DeviceCommand> =
                    serde_json::from_str(&json).unwrap();
                assert!(
                    matches!(envelope.payload, DeviceCommand::Intent(_)),
                    "{name}"
                );
                assert_eq!(pretty(&envelope), json, "{name}");
            }
            "event" => {
                // The same decoder hosts use for ring notifications accepts
                // the target events (bare envelope shape).
                let envelope =
                    decode_event_envelope(json.as_bytes()).unwrap_or_else(|| panic!("{name}"));
                assert!(
                    !matches!(
                        envelope.payload,
                        DeviceEvent::Gesture(_)
                            | DeviceEvent::Battery(_)
                            | DeviceEvent::StateSnapshot(_)
                            | DeviceEvent::Ack(_)
                    ),
                    "{name} is a v0.4 target event"
                );
                assert_eq!(pretty(&envelope), json, "{name}");
            }
            other => panic!("{name}: unexpected message_kind {other}"),
        }
    }
}

#[test]
fn manifest_ref_vector_verifies_against_the_manifest_vector() {
    let reference = match samples::nova_manifest_ref_envelope().payload {
        DeviceEvent::ManifestRef(r) => r,
        other => panic!("{other:?}"),
    };
    let manifest_json = read_lf(&vectors_dir().join("manifest.json")).unwrap();
    let manifest_envelope: ProtocolEnvelope<DeviceEvent> =
        serde_json::from_str(&manifest_json).unwrap();
    let manifest = match manifest_envelope.payload {
        DeviceEvent::Manifest(m) => m,
        other => panic!("{other:?}"),
    };
    assert!(reference.verify(&manifest));
    assert_eq!(reference, ManifestRef::for_manifest(&manifest));
    // …and the registry index carries the same hash for the same manifest.
    let index: serde_json::Value =
        serde_json::from_str(&read_lf(&vectors_dir().join("../../registry/index.json")).unwrap())
            .unwrap();
    let entry = index
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["target_id"] == samples::NOVA_TARGET_ID)
        .expect("nova in registry index");
    assert_eq!(entry["sha256"], reference.sha256);
    assert_eq!(entry["size"], reference.size);
}
