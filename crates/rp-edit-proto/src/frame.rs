//! SysEx frame construction and parsing.

use crate::ProtoError;

/// DigiTech manufacturer ID as it appears after the SysEx start byte.
pub const MANUFACTURER_ID: [u8; 3] = [0x00, 0x00, 0x10];
/// SysEx start-of-message byte.
pub const SYSEX_START: u8 = 0xF0;
/// SysEx end-of-message byte.
pub const SYSEX_END: u8 = 0xF7;

/// Device addressing fields in a DigiTech frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub device_id: u8,
    pub family_id: u8,
    pub product_id: u8,
}

/// A decoded frame with its payload already unpacked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub header: Header,
    pub procedure: u8,
    /// Unpacked payload bytes (may contain values above 0x7F).
    pub payload: Vec<u8>,
}

/// XOR checksum, as computed by the C implementation over every byte after
/// the SysEx start byte.
pub fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |acc, byte| acc ^ byte)
}

/// Pack payload bytes so that every emitted byte is a valid MIDI data byte.
///
/// Each group of seven input bytes is preceded by a status byte holding their
/// most significant bits.
pub fn pack(data: &[u8]) -> Vec<u8> {
    let mut packed = Vec::with_capacity(data.len() + data.len() / 7 + 1);
    for group in data.chunks(7) {
        let mut status = 0u8;
        for (index, byte) in group.iter().enumerate() {
            status |= (byte & 0x80) >> (index + 1);
        }
        packed.push(status);
        packed.extend(group.iter().map(|byte| byte & 0x7F));
    }
    packed
}

/// Reverse of [`pack`]. A trailing partial group is accepted because the last
/// group of a message can hold fewer than seven bytes.
pub fn unpack(packed: &[u8]) -> Vec<u8> {
    let mut data = Vec::with_capacity(packed.len());
    for group in packed.chunks(8) {
        let status = group[0];
        for (index, byte) in group[1..].iter().enumerate() {
            data.push(byte | ((status << (index + 1)) & 0x80));
        }
    }
    data
}

/// Build a complete SysEx frame, including checksum and end byte.
pub fn encode(header: Header, procedure: u8, payload: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(10 + payload.len() + payload.len() / 7);
    frame.push(SYSEX_START);
    frame.extend_from_slice(&MANUFACTURER_ID);
    frame.extend_from_slice(&[
        header.device_id,
        header.family_id,
        header.product_id,
        procedure,
    ]);
    frame.extend_from_slice(&pack(payload));
    let checksum = checksum(&frame[1..]);
    frame.push(checksum);
    frame.push(SYSEX_END);
    frame
}

/// Parse a complete SysEx frame and unpack its payload.
pub fn decode(bytes: &[u8]) -> Result<Frame, ProtoError> {
    if bytes.len() < 10 {
        return Err(ProtoError::TooShort(bytes.len()));
    }
    if bytes[0] != SYSEX_START || bytes[bytes.len() - 1] != SYSEX_END {
        return Err(ProtoError::NotSysEx);
    }
    if bytes[1..4] != MANUFACTURER_ID {
        return Err(ProtoError::BadManufacturer([bytes[1], bytes[2], bytes[3]]));
    }

    let body_end = bytes.len() - 2; // exclude checksum and F7
    let expected = checksum(&bytes[1..body_end]);
    let actual = bytes[body_end];
    if expected != actual {
        return Err(ProtoError::BadChecksum { expected, actual });
    }

    Ok(Frame {
        header: Header {
            device_id: bytes[4],
            family_id: bytes[5],
            product_id: bytes[6],
        },
        procedure: bytes[7],
        payload: unpack(&bytes[8..body_end]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_hacking_example() {
        // USB-MIDI packets from HACKING:
        //   04 F0 00 00 | 04 10 00 5E | 04 02 41 00 | 04 30 09 00 | 07 00 34 F7
        // The trailing 0x07 is the USB-MIDI code-index nibble, not MIDI data.
        let sys_ex = [
            0xF0, 0x00, 0x00, 0x10, 0x00, 0x5E, 0x02, 0x41, 0x00, 0x30, 0x09, 0x00, 0x00, 0x34,
            0xF7,
        ];
        let frame = decode(&sys_ex).expect("valid frame");
        assert_eq!(
            frame.header,
            Header {
                device_id: 0x00,
                family_id: 0x5E,
                product_id: 0x02
            }
        );
        assert_eq!(frame.procedure, 0x41);
        assert_eq!(frame.payload, vec![0x30, 0x09, 0x00, 0x00]);
    }

    #[test]
    fn round_trips_frames_with_high_bytes() {
        let header = Header {
            device_id: 0x7F,
            family_id: 0x5E,
            product_id: 0x02,
        };
        let payload: Vec<u8> = (0..40u8)
            .map(|byte| byte.wrapping_mul(7).wrapping_add(0x80))
            .collect();
        let encoded = encode(header, 0x2B, &payload);
        let decoded = decode(&encoded).expect("round trip");
        assert_eq!(decoded.header, header);
        assert_eq!(decoded.procedure, 0x2B);
        assert_eq!(decoded.payload, payload);
    }

    #[test]
    fn rejects_bad_checksum() {
        let mut frame = encode(
            Header {
                device_id: 0,
                family_id: 0x5E,
                product_id: 2,
            },
            0x41,
            &[1, 2, 3],
        );
        let len = frame.len();
        frame[len - 2] ^= 0xFF;
        assert!(matches!(
            decode(&frame),
            Err(ProtoError::BadChecksum { .. })
        ));
    }

    #[test]
    fn packing_covers_partial_groups() {
        let data = [0x80, 0x00, 0xFF, 0x7F, 0x01, 0x02, 0x03, 0x84];
        assert_eq!(unpack(&pack(&data)), data);
    }
}
