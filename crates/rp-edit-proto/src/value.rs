//! Variable-length integer encoding used inside unpacked payloads.
//!
//! Values that fit in seven bits are stored directly. Larger values are
//! prefixed with `length | 0x80` followed by the bytes big-endian, matching
//! `append_value()`/`unpack_value()` in the C implementation.

/// Append `value` using the DigiTech variable-length encoding.
pub fn write_value(out: &mut Vec<u8>, value: u32) {
    let mut length = 1u32;
    let mut remaining = value >> 8;
    while remaining != 0 {
        length += 1;
        remaining >>= 8;
    }

    if length == 1 && value & 0x80 == 0 {
        out.push(value as u8);
        return;
    }
    // A single byte with the high bit set needs a length prefix of its own.
    if length == 1 {
        length = 2;
    }

    out.push((length as u8) | 0x80);
    for index in 0..length {
        out.push(((value >> (8 * (length - index - 1))) & 0xFF) as u8);
    }
}

/// Read one variable-length value starting at `*offset` and advance it.
///
/// Returns `None` when the buffer is too short for the encoded value.
pub fn read_value(bytes: &[u8], offset: &mut usize) -> Option<u32> {
    let first = *bytes.get(*offset)? as u32;
    *offset += 1;

    if first <= 0x80 {
        return Some(first);
    }

    let length = (first & 0x7F) as usize;
    if *offset + length > bytes.len() {
        return None;
    }

    let mut value = 0u32;
    for index in 0..length {
        value |= (bytes[*offset + index] as u32) << (8 * (length - index - 1));
    }
    *offset += length;
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(value: u32) -> Vec<u8> {
        let mut out = Vec::new();
        write_value(&mut out, value);
        out
    }

    #[test]
    fn seven_bit_values_are_single_bytes() {
        assert_eq!(encode(0), vec![0x00]);
        assert_eq!(encode(99), vec![99]);
        assert_eq!(encode(0x7F), vec![0x7F]);
    }

    #[test]
    fn larger_values_are_length_prefixed() {
        assert_eq!(encode(0x80), vec![0x82, 0x00, 0x80]);
        assert_eq!(encode(0x0A42), vec![0x82, 0x0A, 0x42]);
        assert_eq!(encode(0x0D0BC2), vec![0x83, 0x0D, 0x0B, 0xC2]);
    }

    #[test]
    fn round_trips_boundaries() {
        for value in [0, 1, 0x7F, 0x80, 0xFF, 0x3FFF, 0x4000, 0xFFFFFF, u32::MAX] {
            let encoded = encode(value);
            let mut offset = 0;
            assert_eq!(read_value(&encoded, &mut offset), Some(value));
            assert_eq!(offset, encoded.len());
        }
    }

    #[test]
    fn rejects_truncated_values() {
        let mut offset = 0;
        assert_eq!(read_value(&[0x83, 0x01], &mut offset), None);
    }
}
