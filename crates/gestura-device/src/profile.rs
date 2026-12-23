//! The device profile file format, `gestura.device/1`.
//!
//! Every struct rejects unknown keys, so a typo is an error instead of a
//! setting that silently does nothing. [`DeviceProfile::resolve`] applies
//! overlays and options in a fixed order and validates the result.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use gestura_protocol::{SemanticGesture, SemanticRotateDirection, SemanticSwipeDirection};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PROFILE_FORMAT: &str = "gestura.device/1";
pub const OVERLAY_FORMAT: &str = "gestura.device-overlay/1";

/// A state message is about 480 bytes and can't be split, so a device that
/// takes less would lose every one.
const MIN_MTU: u16 = 490;

/// Why a profile, overlay or option was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileError {
    /// Not JSON, an unknown key, a missing key or a wrong type.
    Parse(String),
    /// Well-formed, but the values contradict each other. One line each.
    Invalid(Vec<String>),
    /// An overlay written for another device.
    WrongDevice {
        expected: String,
        found: String,
    },
    UnknownOption(String),
    UnknownChoice {
        option: String,
        choice: String,
    },
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(e) => write!(f, "can't read the device file: {e}"),
            Self::Invalid(problems) => {
                write!(f, "the device file doesn't add up: {}", problems.join("; "))
            }
            Self::WrongDevice { expected, found } => {
                write!(f, "this overlay is for {found}, not {expected}")
            }
            Self::UnknownOption(option) => write!(f, "this device has no option \"{option}\""),
            Self::UnknownChoice { option, choice } => {
                write!(f, "option \"{option}\" has no choice \"{choice}\"")
            }
        }
    }
}

impl std::error::Error for ProfileError {}

/// Gestures a device can send, by canonical label
/// (`gestura_protocol::gesture_label`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    Tap,
    DoubleTap,
    Hold,
    SwipeLeft,
    SwipeRight,
    RotateCw,
    RotateCcw,
}

impl Gesture {
    pub const ALL: [Self; 7] = [
        Self::Tap,
        Self::DoubleTap,
        Self::Hold,
        Self::SwipeLeft,
        Self::SwipeRight,
        Self::RotateCw,
        Self::RotateCcw,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Tap => "tap",
            Self::DoubleTap => "double_tap",
            Self::Hold => "hold",
            Self::SwipeLeft => "swipe_left",
            Self::SwipeRight => "swipe_right",
            Self::RotateCw => "rotate_cw",
            Self::RotateCcw => "rotate_ccw",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.label() == label)
    }

    /// Bit in C2 byte 2, the ratified 2026-07-09 assignment.
    pub fn mask_bit(self) -> u8 {
        match self {
            Self::Tap => 1 << 0,
            Self::DoubleTap => 1 << 1,
            Self::SwipeLeft => 1 << 2,
            Self::SwipeRight => 1 << 3,
            Self::RotateCw => 1 << 4,
            Self::RotateCcw => 1 << 5,
            Self::Hold => 1 << 6,
        }
    }

    /// The wire form. `duration_ms` is used by [`Gesture::Hold`] only.
    pub fn to_semantic(self, duration_ms: u64) -> SemanticGesture {
        match self {
            Self::Tap => SemanticGesture::Tap,
            Self::DoubleTap => SemanticGesture::DoubleTap,
            Self::Hold => SemanticGesture::Hold { duration_ms },
            Self::SwipeLeft => SemanticGesture::Swipe {
                direction: SemanticSwipeDirection::Left,
            },
            Self::SwipeRight => SemanticGesture::Swipe {
                direction: SemanticSwipeDirection::Right,
            },
            Self::RotateCw => SemanticGesture::Rotate {
                direction: SemanticRotateDirection::Cw,
            },
            Self::RotateCcw => SemanticGesture::Rotate {
                direction: SemanticRotateDirection::Ccw,
            },
        }
    }
}

/// One device, as a file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceProfile {
    pub format: String,
    /// `vendor.model`, lowercase.
    pub id: String,
    pub name: String,
    /// Free word for people and pickers: `ring`, `dial`, …
    pub kind: String,
    /// What the Device Information Service reports as the manufacturer.
    pub vendor: String,
    /// What the Device Information Service reports as the model.
    pub model: String,
    pub hardware_revision: String,
    pub firmware_version: String,
    /// A made-up device that exists to show the format.
    #[serde(default)]
    pub example: bool,
    /// Parts of this file whose numbers are guesses, as key paths.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub estimated: Vec<String>,
    pub wire: Wire,
    pub gestures: BTreeSet<Gesture>,
    pub controls: Vec<Control>,
    #[serde(default)]
    pub haptics: Option<Haptics>,
    #[serde(default)]
    pub streams: Vec<Stream>,
    #[serde(default)]
    pub recognizer: Recognizer,
    pub power: Power,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<DeviceOption>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wire {
    /// `protocol_version` this device puts in its envelopes.
    pub protocol_version: String,
    pub max_mtu: u16,
    #[serde(default = "one")]
    pub max_connections: u8,
    /// Exposes C4 so an unregistered host can read the descriptor.
    #[serde(default)]
    pub self_describing: bool,
    /// Works as a Bluetooth remote until a host takes over (C2 byte 3).
    #[serde(default)]
    pub remote_control: bool,
}

fn one() -> u8 {
    1
}

/// Something the wearer touches, turns, presses or moves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub id: String,
    pub kind: ControlKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Where it sits on a round device. Drawing only; never on the wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    /// `touch_slider`: readings run from 0 to this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<u16>,
    /// `touch_slider`: also senses taps and holds, like a strip with no
    /// separate pad.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub taps: bool,
    /// `touch_slider`: low-to-high travel is a swipe left, not right.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reversed: bool,
    /// `encoder`: steps in a full turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps_per_turn: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlKind {
    TouchPad,
    TouchSlider,
    Button,
    Encoder,
    Motion,
}

impl Waveform {
    pub fn plays_at(&self, rate_hz: u32) -> bool {
        rate_hz >= self.min_rate_hz.unwrap_or(1)
            && self.max_rate_hz.is_none_or(|most| rate_hz <= most)
    }
}

impl Control {
    /// Gestures this control can produce.
    pub fn gestures(&self) -> &'static [Gesture] {
        match self.kind {
            ControlKind::TouchPad | ControlKind::Button => {
                &[Gesture::Tap, Gesture::DoubleTap, Gesture::Hold]
            }
            ControlKind::TouchSlider if self.taps => &[
                Gesture::Tap,
                Gesture::DoubleTap,
                Gesture::Hold,
                Gesture::SwipeLeft,
                Gesture::SwipeRight,
            ],
            ControlKind::TouchSlider => &[Gesture::SwipeLeft, Gesture::SwipeRight],
            ControlKind::Encoder | ControlKind::Motion => &[Gesture::RotateCw, Gesture::RotateCcw],
        }
    }
}

/// Clockwise angles in degrees, 0 at the top. A slider reads 0 at `from_deg`,
/// so `from_deg` may be the larger one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub from_deg: f32,
    pub to_deg: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pattern {
    Confirm,
    Error,
    Tick,
    DoubleTick,
    /// One steady buzz.
    Alert,
    Waveform,
    /// Generic pulse; devices may approximate it with a tick.
    Custom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Haptics {
    pub patterns: BTreeSet<Pattern>,
    /// How long each named pattern plays.
    #[serde(default)]
    pub pattern_ms: BTreeMap<Pattern, u32>,
    #[serde(default)]
    pub waveform: Option<Waveform>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Waveform {
    pub max_samples: u32,
    pub default_rate_hz: u32,
    /// The longest one that plays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_rate_hz: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_rate_hz: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stream {
    pub format: StreamFormat,
    pub rate_hz: u16,
    /// Samples per notification.
    pub batch: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamFormat {
    /// The ratified C3 frame: acceleration, rotation and touch.
    #[serde(rename = "c3.v1")]
    C3V1,
}

/// Thresholds of the simulator's own gesture code. The defaults are the
/// simulator's, picked to be easy to hit with a mouse; no ring uses them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Recognizer {
    pub tap_max_ms: u32,
    /// Two touch or button presses closer than this are a double tap. 0 turns
    /// double taps off.
    pub double_tap_ms: u32,
    pub hold_ms: u32,
    /// Share of the slider a finger must cover.
    pub swipe_min_fraction: f32,
    pub swipe_max_ms: u32,
    pub rotate_mdps: u32,
    pub rotate_min_ms: u32,
}

impl Default for Recognizer {
    fn default() -> Self {
        Self {
            tap_max_ms: 450,
            double_tap_ms: 400,
            hold_ms: 1000,
            swipe_min_fraction: 0.25,
            swipe_max_ms: 1000,
            rotate_mdps: 60_000,
            rotate_min_ms: 250,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum Power {
    /// Plugged in; no battery to report.
    External {},
    Battery(Battery),
}

impl Power {
    pub fn battery(&self) -> Option<&Battery> {
        match self {
            Self::Battery(battery) => Some(battery),
            Self::External {} => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Battery {
    pub capacity_mah: f32,
    /// Open-circuit voltage at rising charge: `[percent, millivolts]`.
    pub curve_mv: Vec<(f32, u16)>,
    pub loads_ua: Loads,
    /// Charge one haptic effect costs.
    #[serde(default)]
    pub haptic_uah: f32,
    #[serde(default = "ten")]
    pub low_percent: u8,
    /// The device shuts itself down here.
    pub shutdown_mv: u16,
    #[serde(default)]
    pub charge: Option<Charge>,
    #[serde(default)]
    pub haptic_gate: Option<HapticGate>,
}

fn ten() -> u8 {
    10
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loads {
    pub active: f32,
    pub idle: f32,
    /// Added while a host is connected.
    pub connected: f32,
    /// Seconds without a gesture before the device idles.
    pub idle_after_s: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Charge {
    pub current_ma: f32,
    pub min_temp_c: f32,
    pub max_temp_c: f32,
    /// Wireless chargers only work in the right position.
    #[serde(default)]
    pub needs_alignment: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HapticGate {
    /// Full strength at or above this.
    pub derate_mv: u16,
    /// Nothing plays below this.
    pub cutoff_mv: u16,
    pub min_temp_c: f32,
}

/// Something the person running the simulator picks, such as a size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceOption {
    pub id: String,
    pub title: String,
    pub default: String,
    pub choices: Vec<Choice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub id: String,
    pub title: String,
    /// JSON merge patch over the profile. Controls are patched by id, see
    /// [`merge_patch`].
    #[serde(default)]
    pub patch: Value,
}

/// Details kept out of the public profile, merged over it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overlay {
    pub format: String,
    /// The `id` of the profile it belongs to.
    pub applies_to: String,
    pub patch: Value,
}

impl Overlay {
    pub fn from_json(json: &str) -> Result<Self, ProfileError> {
        let overlay: Self =
            serde_json::from_str(json).map_err(|e| ProfileError::Parse(e.to_string()))?;
        if overlay.format != OVERLAY_FORMAT {
            return Err(ProfileError::Parse(format!(
                "format is \"{}\", expected \"{OVERLAY_FORMAT}\"",
                overlay.format
            )));
        }
        Ok(overlay)
    }
}

/// RFC 7396 merge patch, with one addition: where both sides are arrays of
/// objects that all carry a string `id`, entries merge by `id` instead of the
/// patch replacing the whole array. That lets an overlay move one control
/// without repeating the others.
pub fn merge_patch(target: &mut Value, patch: &Value) {
    match (target, patch) {
        (Value::Object(target), Value::Object(patch)) => {
            for (key, value) in patch {
                if value.is_null() {
                    target.remove(key);
                } else {
                    merge_patch(target.entry(key.clone()).or_insert(Value::Null), value);
                }
            }
        }
        (Value::Array(target), Value::Array(patch)) if by_id(target) && by_id(patch) => {
            for entry in patch {
                match target.iter_mut().find(|t| t["id"] == entry["id"]) {
                    Some(existing) => merge_patch(existing, entry),
                    None => target.push(entry.clone()),
                }
            }
        }
        (target, Value::Object(patch)) => {
            *target = Value::Object(Default::default());
            merge_patch(target, &Value::Object(patch.clone()));
        }
        (target, patch) => *target = patch.clone(),
    }
}

fn by_id(entries: &[Value]) -> bool {
    !entries.is_empty() && entries.iter().all(|e| e["id"].is_string())
}

impl DeviceProfile {
    /// Reads and validates one file, with every option at its default.
    pub fn from_json(json: &str) -> Result<Self, ProfileError> {
        Self::resolve(json, &[], &BTreeMap::new())
    }

    /// Profile, then overlays in order, then the options (defaults unless
    /// chosen), then validation.
    pub fn resolve(
        json: &str,
        overlays: &[Overlay],
        chosen: &BTreeMap<String, String>,
    ) -> Result<Self, ProfileError> {
        let mut value: Value =
            serde_json::from_str(json).map_err(|e| ProfileError::Parse(e.to_string()))?;
        let id = value["id"].as_str().unwrap_or_default().to_string();
        for overlay in overlays {
            if overlay.applies_to != id {
                return Err(ProfileError::WrongDevice {
                    expected: id,
                    found: overlay.applies_to.clone(),
                });
            }
            merge_patch(&mut value, &overlay.patch);
        }

        let options = parse(value.clone())?.options;
        for option in chosen.keys() {
            if !options.iter().any(|o| &o.id == option) {
                return Err(ProfileError::UnknownOption(option.clone()));
            }
        }
        for option in &options {
            let pick = chosen.get(&option.id).unwrap_or(&option.default);
            let choice = option
                .choices
                .iter()
                .find(|c| &c.id == pick)
                .ok_or_else(|| ProfileError::UnknownChoice {
                    option: option.id.clone(),
                    choice: pick.clone(),
                })?;
            if choice.patch.is_object() {
                merge_patch(&mut value, &choice.patch);
            }
        }

        let profile = parse(value)?;
        let problems = profile.problems();
        if problems.is_empty() {
            Ok(profile)
        } else {
            Err(ProfileError::Invalid(problems))
        }
    }

    pub fn control(&self, id: &str) -> Option<&Control> {
        self.controls.iter().find(|c| c.id == id)
    }

    /// Whether this control makes this gesture with these settings.
    pub fn makes(&self, control: &Control, gesture: Gesture) -> bool {
        control.gestures().contains(&gesture)
            && (gesture != Gesture::DoubleTap || self.recognizer.double_tap_ms > 0)
    }

    /// Everything that contradicts itself, in plain words.
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut check = |ok: bool, message: String| {
            if !ok {
                out.push(message);
            }
        };

        check(
            self.id.split('.').count() == 2
                && self.id.split('.').all(|part| {
                    !part.is_empty()
                        && part
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                }),
            format!("id \"{}\" must be vendor.model in lowercase", self.id),
        );
        check(
            (MIN_MTU..=517).contains(&self.wire.max_mtu),
            format!(
                "wire.max_mtu {} is outside {MIN_MTU} to 517",
                self.wire.max_mtu
            ),
        );
        check(
            self.wire.max_connections >= 1,
            "wire.max_connections must be at least 1".into(),
        );

        let mut seen = BTreeSet::new();
        for control in &self.controls {
            check(
                seen.insert(control.id.as_str()),
                format!("two controls are called \"{}\"", control.id),
            );
            check(
                (control.kind == ControlKind::TouchSlider)
                    == control.resolution.is_some_and(|r| r > 0),
                format!(
                    "\"{}\": resolution belongs to a touch_slider, and it needs one",
                    control.id
                ),
            );
            check(
                !control.taps || control.kind == ControlKind::TouchSlider,
                format!("\"{}\": only a touch_slider has taps", control.id),
            );
            check(
                control.steps_per_turn.is_none() || control.kind == ControlKind::Encoder,
                format!("\"{}\": only an encoder has steps_per_turn", control.id),
            );
        }
        for gesture in &self.gestures {
            check(
                self.controls.iter().any(|c| self.makes(c, *gesture)),
                format!("no control can make a {}", gesture.label()),
            );
        }

        if let Some(haptics) = &self.haptics {
            check(
                haptics.patterns.contains(&Pattern::Waveform) == haptics.waveform.is_some(),
                "haptics.waveform must be there exactly when the waveform pattern is".into(),
            );
            if let Some(waveform) = &haptics.waveform {
                check(
                    waveform.max_samples > 0 && waveform.default_rate_hz > 0,
                    "haptics.waveform needs samples and a rate above 0".into(),
                );
                check(
                    waveform.plays_at(waveform.default_rate_hz),
                    "haptics.waveform: default_rate_hz is outside its own limits".into(),
                );
            }
        }
        check(
            self.streams.len() <= 1,
            "only one raw stream fits on characteristic C3".into(),
        );
        for stream in &self.streams {
            check(
                (1..=20).contains(&stream.batch),
                format!("stream batch {} is outside 1 to 20", stream.batch),
            );
            check(
                stream.rate_hz >= 4 && 1000 / u32::from(stream.rate_hz.max(1)) >= 1,
                format!("stream rate {} Hz is outside 4 to 1000", stream.rate_hz),
            );
        }
        check(
            (0.0..=1.0).contains(&self.recognizer.swipe_min_fraction),
            "recognizer.swipe_min_fraction must be between 0 and 1".into(),
        );

        if let Some(battery) = self.power.battery() {
            check(
                battery.capacity_mah > 0.0,
                "power.capacity_mah must be above 0".into(),
            );
            let curve = &battery.curve_mv;
            check(
                curve.len() >= 2
                    && curve.first().is_some_and(|p| p.0 == 0.0)
                    && curve.last().is_some_and(|p| p.0 == 100.0)
                    && curve
                        .windows(2)
                        .all(|w| w[0].0 < w[1].0 && w[0].1 <= w[1].1),
                "power.curve_mv must rise from 0 to 100 percent".into(),
            );
            if let Some(gate) = &battery.haptic_gate {
                check(
                    gate.cutoff_mv <= gate.derate_mv,
                    "power.haptic_gate: cutoff_mv is above derate_mv".into(),
                );
            }
            if let Some(charge) = &battery.charge {
                check(
                    charge.current_ma > 0.0 && charge.min_temp_c < charge.max_temp_c,
                    "power.charge needs a current and a temperature range".into(),
                );
            }
        }

        let mut options = BTreeSet::new();
        for option in &self.options {
            check(
                options.insert(option.id.as_str()),
                format!("two options are called \"{}\"", option.id),
            );
        }
        out
    }
}

fn parse(value: Value) -> Result<DeviceProfile, ProfileError> {
    let profile: DeviceProfile =
        serde_json::from_value(value).map_err(|e| ProfileError::Parse(e.to_string()))?;
    if profile.format != PROFILE_FORMAT {
        return Err(ProfileError::Parse(format!(
            "format is \"{}\", expected \"{PROFILE_FORMAT}\"",
            profile.format
        )));
    }
    Ok(profile)
}
