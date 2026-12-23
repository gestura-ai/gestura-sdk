//! Device profiles, self-description and the transport seam for Gestura
//! hardware.
//!
//! - [`profile`]: `*.device.json`, the one file that describes a device, plus
//!   overlays and options. New hardware is a new file, not new code.
//! - [`descriptor`]: the small public part of a profile, and the chunked read
//!   an unregistered device can use to describe itself.
//! - [`gatt`]: the characteristics a profile exposes and what each allows.
//! - [`link`]: [`DeviceLink`](link::DeviceLink), the byte-level seam that a
//!   Bluetooth central and the simulator both implement.
//! - [`session`]: [`DeviceSession`](session::DeviceSession), the protocol on
//!   top of any link.
//! - [`conformance`]: test cases shared with the ring firmware.
//! - [`registry`]: known profiles, looked up by what the device reports.
//!
//! No I/O and no async runtime: like `gestura-protocol`, this crate compiles
//! for `wasm32-unknown-unknown`.

pub mod conformance;
pub mod descriptor;
pub mod gatt;
pub mod link;
pub mod profile;
pub mod registry;
pub mod session;

pub use descriptor::DeviceDescriptor;
pub use gatt::{AttError, Characteristic, Properties};
pub use link::{DeviceLink, LinkError, MAX_VALUE, NotifyFn};
pub use profile::{DeviceProfile, Gesture, Overlay, ProfileError};
pub use registry::ProfileRegistry;
pub use session::{DeviceSession, SessionEvent};
