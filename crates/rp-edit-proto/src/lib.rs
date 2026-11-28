//! Framing and byte-level encoding for the DigiTech SysEx protocol used by RP
//! and GNX guitar processors.
//!
//! A frame looks like this:
//!
//! ```text
//! F0  00 00 10  device family product  procedure  <packed payload>  checksum  F7
//! ^   ^ manufacturer ID                ^ command                    ^ XOR of all
//! SysEx                                                        bytes after F0
//! ```
//!
//! Payload bytes are packed so that no data byte has its most significant bit
//! set (7 MIDI data bytes plus one status byte per group of 7).
//!
//! See `reference/HACKING` for the original protocol notes.

pub mod frame;
pub mod ids;
pub mod message;
pub mod value;

pub use frame::{checksum, decode, encode, pack, unpack, Frame, Header, MANUFACTURER_ID};
pub use message::{DeviceConfiguration, Linkable, Message, MessageId, Notification, Param};
pub use value::{read_value, write_value};

/// Error type shared by the protocol module.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ProtoError {
    #[error("message is too short ({0} bytes)")]
    TooShort(usize),
    #[error("message does not start with F0 or end with F7")]
    NotSysEx,
    #[error("unexpected manufacturer ID {0:02X?}")]
    BadManufacturer([u8; 3]),
    #[error("checksum mismatch: expected {expected:02X}, got {actual:02X}")]
    BadChecksum { expected: u8, actual: u8 },
}
