//! The protocol on top of a link: gestures in, haptics out, settings, state.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use tokio::sync::Mutex;

use gestura_protocol::{
    AckPayload, BleBatteryData, DeviceCommand, DeviceEvent, DeviceStateSnapshot,
    HapticCommandPayload, RingConfig, SemanticGestureEvent, SemanticHapticPattern, SensorFrame,
    command_envelope, decode_event_envelope, decode_gesture_notification,
};

use crate::descriptor::{self, DeviceDescriptor};
use crate::gatt::{AttError, Characteristic};
use crate::link::{DeviceLink, LinkError, MAX_VALUE};
use crate::registry::ProfileRegistry;

/// Something the device sent, decoded.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionEvent {
    Gesture(SemanticGestureEvent),
    Battery(u8),
    State(Box<DeviceStateSnapshot>),
    Ack(AckPayload),
    Frame(SensorFrame),
}

pub type EventFn = Arc<dyn Fn(SessionEvent) + Send + Sync>;

pub struct DeviceSession {
    link: Arc<dyn DeviceLink>,
    descriptor: Option<DeviceDescriptor>,
    sequence: AtomicU64,
    /// This session turned the device's Bluetooth-remote mode off.
    took_over: AtomicBool,
    /// Keeps the pieces of two commands apart.
    sending: Mutex<()>,
}

impl DeviceSession {
    /// Works out what the device is and starts listening.
    pub async fn open(
        link: Arc<dyn DeviceLink>,
        registry: &ProfileRegistry,
        on_event: EventFn,
    ) -> Result<Self, LinkError> {
        let descriptor = identify(link.as_ref(), registry).await?;
        for characteristic in [
            Characteristic::GestureEvent,
            Characteristic::BatteryLevel,
            Characteristic::StateSnapshot,
        ] {
            if link.has(characteristic) {
                listen(link.as_ref(), characteristic, on_event.clone()).await?;
            }
        }
        Ok(Self {
            link,
            descriptor,
            sequence: AtomicU64::new(1),
            took_over: AtomicBool::new(false),
            sending: Mutex::new(()),
        })
    }

    /// `None` for a device nobody has described: treat it as a plain ring.
    pub fn descriptor(&self) -> Option<&DeviceDescriptor> {
        self.descriptor.as_ref()
    }

    /// Sends a haptic and returns its sequence number; the matching
    /// [`SessionEvent::Ack`] says what the device did with it.
    ///
    /// A command longer than one write goes as several, one after the other;
    /// the device joins them until the JSON is complete (PROTOCOL.md, "Long
    /// commands").
    pub async fn haptic(&self, pattern: SemanticHapticPattern) -> Result<u64, LinkError> {
        let sequence = self.sequence.fetch_add(1, Ordering::Relaxed);
        let envelope = command_envelope(
            sequence,
            DeviceCommand::Haptic(HapticCommandPayload { pattern }),
        );
        let bytes = serde_json::to_vec(&envelope).expect("an envelope is plain data");
        let size = self.link.max_write().clamp(1, MAX_VALUE);
        let _turn = self.sending.lock().await;
        for piece in bytes.chunks(size) {
            self.link
                .write(Characteristic::HapticCommand, piece)
                .await?;
        }
        Ok(sequence)
    }

    pub async fn config(&self) -> Result<RingConfig, LinkError> {
        Ok(RingConfig::from_bytes(
            &self.link.read(Characteristic::Config).await?,
        ))
    }

    /// Reads, changes and writes back, so settings made elsewhere survive.
    pub async fn update_config(
        &self,
        change: impl FnOnce(&mut RingConfig) + Send,
    ) -> Result<RingConfig, LinkError> {
        let mut config = self.config().await?;
        change(&mut config);
        self.link
            .write(Characteristic::Config, &config.to_bytes())
            .await?;
        Ok(config)
    }

    /// Stops the device acting as a Bluetooth remote while this session owns
    /// it. [`DeviceSession::close`] turns it back on.
    pub async fn take_over(&self) -> Result<(), LinkError> {
        self.update_config(|c| c.hid_enabled = false).await?;
        self.took_over.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Starts or stops the raw stream: the setting and the subscription.
    pub async fn stream(&self, on_event: Option<EventFn>) -> Result<(), LinkError> {
        let on = on_event.is_some();
        match on_event {
            Some(on_event) => {
                listen(self.link.as_ref(), Characteristic::RawStream, on_event).await?;
            }
            None => self.link.unsubscribe(Characteristic::RawStream).await?,
        }
        self.update_config(|c| c.raw_stream_opt_in = on).await?;
        Ok(())
    }

    pub async fn close(self) {
        if self.took_over.load(Ordering::Relaxed) {
            // Best effort: the link may already be gone.
            let _ = self.update_config(|c| c.hid_enabled = true).await;
        }
        self.link.disconnect().await;
    }
}

async fn identify(
    link: &dyn DeviceLink,
    registry: &ProfileRegistry,
) -> Result<Option<DeviceDescriptor>, LinkError> {
    let mut names = Vec::new();
    for characteristic in [
        Characteristic::Manufacturer,
        Characteristic::Model,
        Characteristic::HardwareRevision,
    ] {
        names.push(if link.has(characteristic) {
            String::from_utf8_lossy(&link.read(characteristic).await?).into_owned()
        } else {
            String::new()
        });
    }
    if let Some(profile) = registry.identify(&names[0], &names[1], &names[2]) {
        return Ok(Some(profile.into()));
    }
    if link.has(Characteristic::Descriptor) {
        return read_descriptor(link).await.map(Some);
    }
    Ok(None)
}

async fn read_descriptor(link: &dyn DeviceLink) -> Result<DeviceDescriptor, LinkError> {
    let malformed = || LinkError::Transport("the device's description doesn't make sense".into());
    let mut json = Vec::new();
    let mut index = 0u16;
    loop {
        link.write(Characteristic::Descriptor, &index.to_le_bytes())
            .await?;
        let bytes = link.read(Characteristic::Descriptor).await?;
        let (got, count, payload) = descriptor::parse_chunk(&bytes).ok_or_else(malformed)?;
        if got != index {
            return Err(malformed());
        }
        json.extend_from_slice(payload);
        index += 1;
        if index == count {
            break;
        }
    }
    DeviceDescriptor::from_bytes(&json).ok_or_else(malformed)
}

async fn listen(
    link: &dyn DeviceLink,
    characteristic: Characteristic,
    on_event: EventFn,
) -> Result<(), LinkError> {
    link.subscribe(
        characteristic,
        Arc::new(move |bytes| {
            if let Some(event) = decode(characteristic, bytes) {
                on_event(event);
            }
        }),
    )
    .await
}

/// Decodes one notification. Anything malformed is dropped, never guessed.
pub fn decode(characteristic: Characteristic, bytes: &[u8]) -> Option<SessionEvent> {
    match characteristic {
        Characteristic::GestureEvent => {
            decode_gesture_notification(bytes).map(SessionEvent::Gesture)
        }
        // Devices send one byte; simulators before 0.2 sent JSON.
        Characteristic::BatteryLevel => match bytes {
            [level] => Some(SessionEvent::Battery(*level)),
            _ => serde_json::from_slice::<BleBatteryData>(bytes)
                .ok()
                .map(|b| SessionEvent::Battery(b.level)),
        },
        Characteristic::StateSnapshot => match decode_event_envelope(bytes)?.payload {
            DeviceEvent::StateSnapshot(state) => Some(SessionEvent::State(Box::new(state))),
            DeviceEvent::Ack(ack) => Some(SessionEvent::Ack(ack)),
            DeviceEvent::Battery(battery) => Some(SessionEvent::Battery(battery.level_percent)),
            _ => None,
        },
        Characteristic::RawStream => SensorFrame::decode(bytes).ok().map(SessionEvent::Frame),
        _ => None,
    }
}

impl DeviceSession {
    /// The ATT error behind a refused call, if that is what happened.
    pub fn refused(error: &LinkError) -> Option<AttError> {
        match error {
            LinkError::Att(e) => Some(*e),
            _ => None,
        }
    }
}
