//! The device file: what it accepts, and how overlays and options change it.

use std::collections::BTreeMap;

use gestura_device::descriptor::{self, DeviceDescriptor};
use gestura_device::profile::merge_patch;
use gestura_device::registry::{B1, DESK_DIAL};
use gestura_device::{Characteristic, DeviceProfile, Overlay, ProfileError, ProfileRegistry};
use serde_json::{Value, json};

fn b1_with(patch: Value) -> Result<DeviceProfile, ProfileError> {
    let overlay = Overlay {
        format: "gestura.device-overlay/1".into(),
        applies_to: "gestura.b1".into(),
        patch,
    };
    DeviceProfile::resolve(B1, &[overlay], &BTreeMap::new())
}

fn why(result: Result<DeviceProfile, ProfileError>) -> String {
    result.expect_err("should be refused").to_string()
}

#[test]
fn built_in_files_are_valid_and_survive_a_round_trip() {
    for json in [B1, DESK_DIAL] {
        let profile = DeviceProfile::from_json(json).unwrap();
        let again = serde_json::to_string(&profile).unwrap();
        assert_eq!(DeviceProfile::from_json(&again).unwrap(), profile);
    }
}

#[test]
fn a_typo_is_an_error() {
    let message = why(b1_with(json!({ "recogniser": { "hold_ms": 1 } })));
    assert!(message.contains("recogniser"), "{message}");
}

#[test]
fn contradictions_are_named_in_plain_words() {
    let message = why(b1_with(json!({
        "controls": [{ "id": "motion", "kind": "button" }],
        "wire": { "max_mtu": 9 }
    })));
    assert!(
        message.contains("no control can make a rotate_cw"),
        "{message}"
    );
    assert!(message.contains("wire.max_mtu 9"), "{message}");
}

#[test]
fn a_battery_curve_must_rise() {
    let message = why(b1_with(
        json!({ "power": { "curve_mv": [[0, 4200], [100, 3300]] } }),
    ));
    assert!(message.contains("curve_mv"), "{message}");
}

#[test]
fn overlays_change_one_control_without_repeating_the_rest() {
    let profile = b1_with(json!({
        "controls": [
            { "id": "slider", "label": "New name" },
            { "id": "side", "kind": "button" }
        ]
    }))
    .unwrap();
    let ids: Vec<_> = profile.controls.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["slider", "motion", "side"]);
    let slider = profile.control("slider").unwrap();
    assert_eq!(slider.label.as_deref(), Some("New name"));
    assert_eq!(slider.resolution, Some(1000));
}

#[test]
fn an_overlay_for_another_device_is_refused() {
    let overlay = Overlay::from_json(
        r#"{ "format": "gestura.device-overlay/1", "applies_to": "other.thing", "patch": {} }"#,
    )
    .unwrap();
    let result = DeviceProfile::resolve(B1, &[overlay], &BTreeMap::new());
    assert!(matches!(result, Err(ProfileError::WrongDevice { .. })));
}

#[test]
fn options_apply_their_default_until_one_is_chosen() {
    let options = json!({ "options": [{
        "id": "side", "title": "Side", "default": "left",
        "choices": [
            { "id": "left", "title": "Left" },
            { "id": "right", "title": "Right",
              "patch": { "controls": [{ "id": "slider", "reversed": true }] } }
        ]
    }]});
    let overlay = Overlay {
        format: "gestura.device-overlay/1".into(),
        applies_to: "gestura.b1".into(),
        patch: options,
    };
    let with = |option: &str, choice: &str| {
        let chosen = BTreeMap::from([(option.to_string(), choice.to_string())]);
        DeviceProfile::resolve(B1, std::slice::from_ref(&overlay), &chosen)
    };
    assert!(
        !with("side", "left")
            .unwrap()
            .control("slider")
            .unwrap()
            .reversed
    );
    assert!(
        with("side", "right")
            .unwrap()
            .control("slider")
            .unwrap()
            .reversed
    );
    assert!(matches!(
        with("side", "up"),
        Err(ProfileError::UnknownChoice { .. })
    ));
    assert!(matches!(
        with("size", "8"),
        Err(ProfileError::UnknownOption(_))
    ));
}

#[test]
fn merge_patch_follows_the_standard_away_from_id_lists() {
    // Cases from RFC 7396, appendix A.
    for (target, patch, expected) in [
        (json!({"a":"b"}), json!({"a":"c"}), json!({"a":"c"})),
        (json!({"a":"b"}), json!({"b":"c"}), json!({"a":"b","b":"c"})),
        (json!({"a":"b"}), json!({"a":null}), json!({})),
        (json!({"a":["b"]}), json!({"a":"c"}), json!({"a":"c"})),
        (
            json!({"a":{"b":"c"}}),
            json!({"a":{"b":"d","c":null}}),
            json!({"a":{"b":"d"}}),
        ),
        (json!({"a":[{"b":"c"}]}), json!({"a":[1]}), json!({"a":[1]})),
        (json!(["a", "b"]), json!(["c", "d"]), json!(["c", "d"])),
        (json!({"a":"foo"}), json!(null), json!(null)),
        (
            json!({}),
            json!({"a":{"bb":{"ccc":null}}}),
            json!({"a":{"bb":{}}}),
        ),
    ] {
        let mut value = target;
        merge_patch(&mut value, &patch);
        assert_eq!(value, expected);
    }
}

#[test]
fn a_description_survives_being_read_in_chunks() {
    let registry = ProfileRegistry::builtin();
    for profile in registry.iter() {
        let sent = DeviceDescriptor::from(profile);
        let json = sent.to_bytes();
        let mut got = Vec::new();
        let mut index = 0;
        while let Some(bytes) = descriptor::chunk(&json, index) {
            assert!(bytes.len() <= 512, "a chunk must fit an attribute");
            let (at, count, payload) = descriptor::parse_chunk(&bytes).unwrap();
            assert_eq!(at, index);
            assert!(index < count);
            got.extend_from_slice(payload);
            index += 1;
        }
        assert_eq!(DeviceDescriptor::from_bytes(&got), Some(sent));
    }
}

#[test]
fn a_newer_devices_description_still_reads() {
    let registry = ProfileRegistry::builtin();
    let mut json =
        serde_json::to_value(DeviceDescriptor::from(registry.iter().next().unwrap())).unwrap();
    json["something_new"] = json!(1);
    assert!(DeviceDescriptor::from_bytes(json.to_string().as_bytes()).is_some());
}

#[test]
fn a_device_is_found_by_what_it_reports() {
    let mut registry = ProfileRegistry::builtin();
    let find = |r: &ProfileRegistry, revision: &str| {
        r.identify("Gestura AI", "Haptica B1", revision)
            .map(|p| p.hardware_revision.clone())
    };
    // An unknown revision falls back to the model.
    assert_eq!(find(&registry, "Z").as_deref(), Some(""));
    let mut newer = registry.get("gestura.b1").unwrap().clone();
    newer.id = "gestura.b1_next".into();
    newer.hardware_revision = "Z".into();
    registry.add(newer);
    assert_eq!(find(&registry, "Z").as_deref(), Some("Z"));
    assert_eq!(registry.identify("Someone", "Else", ""), None);
}

#[test]
fn characteristics_and_uuids_map_both_ways() {
    for c in Characteristic::ALL {
        assert_eq!(Characteristic::from_uuid(c.uuid()), Some(c));
    }
}

#[test]
fn a_gesture_the_settings_rule_out_is_an_error() {
    let problem = |patch: serde_json::Value| {
        let mut value: serde_json::Value = serde_json::from_str(B1).unwrap();
        merge_patch(&mut value, &patch);
        DeviceProfile::from_json(&value.to_string())
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };
    assert!(problem(json!({ "recognizer": { "double_tap_ms": 0 } })).contains("double_tap"));
    assert!(
        problem(json!({ "haptics": { "waveform": { "max_rate_hz": 4000 } } }))
            .contains("default_rate_hz")
    );
    assert_eq!(problem(json!({})), "");
}
