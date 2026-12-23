//! The seam between the protocol and whatever carries it.
//!
//! A Bluetooth central implements [`DeviceLink`] once, the simulator
//! implements it once, and everything above is the same code for both. The
//! seam is at bytes, not at gestures: a gesture-level seam would let the
//! simulator skip the very encoding and limits it exists to test. It is the
//! Rust twin of the TypeScript SDK's `RingTransport`.

use std::fmt;
use std::sync::Arc;

use async_trait::async_trait;

use crate::gatt::{AttError, Characteristic};

/// Bluetooth's longest value.
pub const MAX_VALUE: usize = 512;

/// Called with the raw bytes of each notification, in order.
pub type NotifyFn = Arc<dyn Fn(&[u8]) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkError {
    /// The device answered, with an error.
    Att(AttError),
    /// The connection is gone.
    Disconnected,
    /// The radio, socket or operating system failed.
    Transport(String),
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Att(e) => e.fmt(f),
            Self::Disconnected => f.write_str("not connected"),
            Self::Transport(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for LinkError {}

impl From<AttError> for LinkError {
    fn from(e: AttError) -> Self {
        Self::Att(e)
    }
}

/// An open connection to one device.
#[async_trait]
pub trait DeviceLink: Send + Sync {
    /// Whether the device has this characteristic.
    fn has(&self, characteristic: Characteristic) -> bool;

    async fn read(&self, characteristic: Characteristic) -> Result<Vec<u8>, LinkError>;

    /// The most bytes one plain write carries: the MTU less 3, and never more
    /// than [`MAX_VALUE`]. A link that can't tell answers 180, which every
    /// connection that can carry a state message takes.
    fn max_write(&self) -> usize;

    /// One write with response, of at most [`max_write`](Self::max_write)
    /// bytes. [`DeviceSession`](crate::DeviceSession) splits longer commands.
    async fn write(&self, characteristic: Characteristic, bytes: &[u8]) -> Result<(), LinkError>;

    /// Turns notifications on. One subscriber per characteristic; a second
    /// call replaces the first.
    async fn subscribe(
        &self,
        characteristic: Characteristic,
        on_notify: NotifyFn,
    ) -> Result<(), LinkError>;

    async fn unsubscribe(&self, characteristic: Characteristic) -> Result<(), LinkError>;

    async fn disconnect(&self);
}
