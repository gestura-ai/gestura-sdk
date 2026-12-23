//! Known devices, looked up by what the Device Information Service reports.

use crate::profile::{DeviceProfile, ProfileError};

#[derive(Debug, Clone, Default)]
pub struct ProfileRegistry {
    profiles: Vec<DeviceProfile>,
}

impl ProfileRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// The device files shipped with this crate.
    pub fn builtin() -> Self {
        let mut registry = Self::new();
        for json in [B1, DESK_DIAL] {
            registry
                .add_json(json)
                .expect("built-in device files are tested");
        }
        registry
    }

    pub fn add(&mut self, profile: DeviceProfile) {
        self.profiles.retain(|p| p.id != profile.id);
        self.profiles.push(profile);
    }

    pub fn add_json(&mut self, json: &str) -> Result<(), ProfileError> {
        self.add(DeviceProfile::from_json(json)?);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&DeviceProfile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &DeviceProfile> {
        self.profiles.iter()
    }

    /// Exact hardware revision first, then any revision of the same model.
    pub fn identify(&self, vendor: &str, model: &str, revision: &str) -> Option<&DeviceProfile> {
        let mut same = self
            .profiles
            .iter()
            .filter(|p| p.vendor == vendor && p.model == model);
        same.clone()
            .find(|p| p.hardware_revision == revision)
            .or_else(|| same.next())
    }
}

/// Haptica Harmony B1, public details only.
pub const B1: &str = include_str!("../devices/b1.device.json");
/// A made-up desk dial that shares nothing with a ring but the protocol.
pub const DESK_DIAL: &str = include_str!("../devices/example-desk-dial.device.json");
