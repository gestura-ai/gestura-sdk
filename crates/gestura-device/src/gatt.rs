//! The Bluetooth characteristics a device exposes, and what each allows.
//!
//! The UUIDs come from `gestura-protocol`; this module only says which of
//! them a given profile has.

use std::fmt;

use gestura_protocol::ring_uuids;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::profile::DeviceProfile;

/// PROPOSED, not ratified: device descriptor, read + write (ordinal C4).
pub const DESCRIPTOR_UUID: Uuid = Uuid::from_u128(0xE3B742D4_51C9_4F0E_9D26_7A48C1F0B9C4);
/// Bluetooth SIG Device Information Service.
pub const DEVICE_INFORMATION_SERVICE: Uuid = sig(0x180A);

const fn sig(short: u16) -> Uuid {
    Uuid::from_u128(0x0000_0000_0000_1000_8000_0080_5F9B_34FB | ((short as u128) << 96))
}

/// Everything a link can address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Characteristic {
    HapticCommand,
    GestureEvent,
    BatteryLevel,
    OtaUpdate,
    StateSnapshot,
    Config,
    RawStream,
    /// Proposed C4.
    Descriptor,
    Manufacturer,
    Model,
    HardwareRevision,
    FirmwareRevision,
}

impl Characteristic {
    pub const ALL: [Self; 12] = [
        Self::HapticCommand,
        Self::GestureEvent,
        Self::BatteryLevel,
        Self::OtaUpdate,
        Self::StateSnapshot,
        Self::Config,
        Self::RawStream,
        Self::Descriptor,
        Self::Manufacturer,
        Self::Model,
        Self::HardwareRevision,
        Self::FirmwareRevision,
    ];

    pub fn uuid(self) -> Uuid {
        match self {
            Self::HapticCommand => ring_uuids::HAPTIC_COMMAND_UUID,
            Self::GestureEvent => ring_uuids::GESTURE_EVENT_UUID,
            Self::BatteryLevel => ring_uuids::BATTERY_LEVEL_UUID,
            Self::OtaUpdate => ring_uuids::OTA_UPDATE_UUID,
            Self::StateSnapshot => ring_uuids::STATE_SNAPSHOT_UUID,
            Self::Config => ring_uuids::CONFIG_UUID,
            Self::RawStream => ring_uuids::RAW_SENSOR_STREAM_UUID,
            Self::Descriptor => DESCRIPTOR_UUID,
            Self::Manufacturer => sig(0x2A29),
            Self::Model => sig(0x2A24),
            Self::HardwareRevision => sig(0x2A27),
            Self::FirmwareRevision => sig(0x2A26),
        }
    }

    pub fn from_uuid(uuid: Uuid) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.uuid() == uuid)
    }

    /// The service it lives in.
    pub fn service(self) -> Uuid {
        match self {
            Self::Manufacturer | Self::Model | Self::HardwareRevision | Self::FirmwareRevision => {
                DEVICE_INFORMATION_SERVICE
            }
            _ => ring_uuids::HAPTIC_SERVICE_UUID,
        }
    }

    pub fn properties(self) -> Properties {
        let p = |read, write, notify, indicate, bonded| Properties {
            read,
            write,
            notify,
            indicate,
            bonded,
        };
        match self {
            Self::HapticCommand => p(false, true, false, false, true),
            Self::GestureEvent => p(false, false, true, false, false),
            Self::BatteryLevel | Self::StateSnapshot => p(true, false, true, false, false),
            Self::OtaUpdate => p(false, true, false, true, true),
            Self::Config => p(true, true, false, false, true),
            Self::RawStream => p(false, false, true, false, true),
            Self::Descriptor => p(true, true, false, false, false),
            Self::Manufacturer | Self::Model | Self::HardwareRevision | Self::FirmwareRevision => {
                p(true, false, false, false, false)
            }
        }
    }

    /// Whether a device with this profile has it.
    pub fn present_on(self, profile: &DeviceProfile) -> bool {
        match self {
            Self::HapticCommand => profile.haptics.is_some(),
            Self::BatteryLevel => profile.power.battery().is_some(),
            Self::RawStream => !profile.streams.is_empty(),
            Self::Descriptor => profile.wire.self_describing,
            _ => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Properties {
    pub read: bool,
    pub write: bool,
    pub notify: bool,
    pub indicate: bool,
    /// Needs a bonded, encrypted link.
    pub bonded: bool,
}

/// The ATT error a device answers with. Codes are the Bluetooth ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttError {
    ReadNotPermitted,
    WriteNotPermitted,
    InsufficientAuthentication,
    RequestNotSupported,
    InvalidOffset,
    AttributeNotFound,
    InvalidAttributeLength,
    ValueNotAllowed,
}

impl AttError {
    pub fn code(self) -> u8 {
        match self {
            Self::ReadNotPermitted => 0x02,
            Self::WriteNotPermitted => 0x03,
            Self::InsufficientAuthentication => 0x05,
            Self::RequestNotSupported => 0x06,
            Self::InvalidOffset => 0x07,
            Self::AttributeNotFound => 0x0A,
            Self::InvalidAttributeLength => 0x0D,
            Self::ValueNotAllowed => 0x13,
        }
    }
}

impl fmt::Display for AttError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::ReadNotPermitted => "this can't be read",
            Self::WriteNotPermitted => "this can't be written",
            Self::InsufficientAuthentication => "the link isn't bonded",
            Self::RequestNotSupported => "the device doesn't support this yet",
            Self::InvalidOffset => "the offset is past the end",
            Self::AttributeNotFound => "the device doesn't have this",
            Self::InvalidAttributeLength => "wrong length",
            Self::ValueNotAllowed => "the device refused the value",
        };
        write!(f, "{text} (ATT 0x{:02x})", self.code())
    }
}

impl std::error::Error for AttError {}
