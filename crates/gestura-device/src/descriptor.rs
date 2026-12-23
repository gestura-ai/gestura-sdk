//! What a device says about itself: the public part of its profile, small
//! enough to read over Bluetooth in one or two chunks.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::profile::{
    Control, ControlKind, DeviceProfile, Gesture, Pattern, StreamFormat, Waveform,
};

pub const DESCRIPTOR_FORMAT: &str = "gestura.descriptor/1";
/// Bytes of JSON per chunk: a 512-byte attribute less the 4-byte header, the
/// layout v0.4 ratified for target manifests.
pub const CHUNK_PAYLOAD: usize = 508;

/// Unknown keys are ignored here, unlike in a profile file: a host must be
/// able to read a newer device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceDescriptor {
    pub format: String,
    pub id: String,
    pub name: String,
    pub kind: String,
    pub vendor: String,
    pub model: String,
    pub hardware_revision: String,
    pub gestures: BTreeSet<Gesture>,
    pub controls: Vec<ControlSummary>,
    pub haptics: Option<HapticsSummary>,
    pub streams: Vec<StreamFormat>,
    pub power: PowerSummary,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlSummary {
    pub id: String,
    pub kind: ControlKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HapticsSummary {
    pub patterns: BTreeSet<Pattern>,
    pub waveform: Option<Waveform>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerSummary {
    pub battery: bool,
    pub rechargeable: bool,
}

impl From<&DeviceProfile> for DeviceDescriptor {
    fn from(profile: &DeviceProfile) -> Self {
        let battery = profile.power.battery();
        Self {
            format: DESCRIPTOR_FORMAT.into(),
            id: profile.id.clone(),
            name: profile.name.clone(),
            kind: profile.kind.clone(),
            vendor: profile.vendor.clone(),
            model: profile.model.clone(),
            hardware_revision: profile.hardware_revision.clone(),
            gestures: profile.gestures.clone(),
            controls: profile
                .controls
                .iter()
                .map(|Control { id, kind, .. }| ControlSummary {
                    id: id.clone(),
                    kind: *kind,
                })
                .collect(),
            haptics: profile.haptics.as_ref().map(|h| HapticsSummary {
                patterns: h.patterns.clone(),
                waveform: h.waveform.clone(),
            }),
            streams: profile.streams.iter().map(|s| s.format).collect(),
            power: PowerSummary {
                battery: battery.is_some(),
                rechargeable: battery.is_some_and(|b| b.charge.is_some()),
            },
        }
    }
}

impl DeviceDescriptor {
    pub fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("a descriptor is plain data")
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(bytes)
            .ok()
            .filter(|d| d.format == DESCRIPTOR_FORMAT)
    }
}

/// Device side: the bytes a read of chunk `index` returns.
pub fn chunk(json: &[u8], index: u16) -> Option<Vec<u8>> {
    let count = json.len().div_ceil(CHUNK_PAYLOAD).max(1);
    let index = usize::from(index);
    if index >= count {
        return None;
    }
    let end = json.len().min((index + 1) * CHUNK_PAYLOAD);
    let mut out = Vec::with_capacity(4 + CHUNK_PAYLOAD);
    out.extend((index as u16).to_le_bytes());
    out.extend((count as u16).to_le_bytes());
    out.extend(&json[index * CHUNK_PAYLOAD..end]);
    Some(out)
}

/// Host side: splits a chunk into `(index, count, payload)`.
pub fn parse_chunk(bytes: &[u8]) -> Option<(u16, u16, &[u8])> {
    let (header, payload) = bytes.split_at_checked(4)?;
    let index = u16::from_le_bytes([header[0], header[1]]);
    let count = u16::from_le_bytes([header[2], header[3]]);
    (index < count).then_some((index, count, payload))
}
