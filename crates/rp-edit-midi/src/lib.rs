//! MIDI transport and device service for DigiTech RP processors.
//!
//! The service owns a worker thread that talks to one transport (real MIDI or
//! the mock used by tests). Requests carry a deadline and are matched by the
//! message ID they expect, so a silent device produces a timeout instead of a
//! hang. Unsolicited parameter values and device notifications are forwarded
//! to the application over an event channel.

pub mod service;
pub mod transport;

pub use service::{
    DeviceIdentity, DeviceService, DownloadedPreset, Event, ServiceError, DEFAULT_TIMEOUT,
};
pub use transport::{
    list_ports, MidiError, MidiTransport, MockLog, MockTransport, Transport, DEVICE_NAME_FILTER,
};
