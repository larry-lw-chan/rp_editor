//! The generated ID table must stay in sync with the archived C header.

use rp_edit_proto::ids;

/// Sample across #define constants, enums, negatives and large packed values.
const SAMPLES: &[(&str, i32)] = &[
    ("AMP_GAIN", 2497),
    ("PRESET_LEVEL", 2626),
    ("EXP_VOLUME_PRE_FX", 854594),
    ("WAH_POSITION", 3),
    ("EXP_POSITION", 19),
    ("ACK", 126),
    ("NACK", 127),
    ("LOAD_EDIT_BUFFER_PRESET", 56),
    ("RECEIVE_PRESET_START", 43),
    ("GENETX_TYPE_NOT_SET", -1),
    ("REVERB_TYPE_EMT240_PLATE", 1151),
    ("RP250", 2),
    ("EQ_TYPE_BRIGHT", 1474),
    ("CHORUS_TYPE_OCTAVER", 901),
    ("DELAY_RP500_TYPE_REVERSE", 1064),
];

#[test]
fn generated_constants_match_the_c_header() {
    // reference/gdigi.h holds parameter/message IDs; reference/effects.h holds product IDs.
    let header = concat!(
        include_str!("../../../reference/gdigi.h"),
        "\n",
        include_str!("../../../reference/effects.h"),
    );
    for (name, expected) in SAMPLES {
        assert_eq!(
            ids::lookup(name),
            Some(*expected),
            "{name} is missing or wrong in the generated ids.rs"
        );
        let values = numbers_after(header, name);
        assert!(
            values.contains(expected),
            "gdigi.h has {name} = {values:?}, generated ids.rs says {expected}"
        );
    }
}

#[test]
fn registry_is_sorted_and_unique() {
    let mut previous: Option<&str> = None;
    for (name, _) in ids::NAMES {
        if let Some(previous) = previous {
            assert!(previous < *name, "{name} is out of order or duplicated");
        }
        previous = Some(name);
    }
}

/// All integer literals that directly follow `name` in gdigi.h.
fn numbers_after(header: &str, name: &str) -> Vec<i32> {
    let mut found = Vec::new();
    for line in header.lines() {
        let mut search_from = 0;
        while let Some(relative) = line[search_from..].find(name) {
            let start = search_from + relative;
            let end = start + name.len();
            search_from = end;

            let before_ok = line[..start]
                .chars()
                .next_back()
                .map_or(true, |c| !is_identifier_char(c));
            let after_ok = line[end..]
                .chars()
                .next()
                .map_or(true, |c| !is_identifier_char(c));
            if !(before_ok && after_ok) {
                continue;
            }

            if let Some(value) = parse_leading_number(&line[end..]) {
                found.push(value);
            }
        }
    }
    found
}

fn is_identifier_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Parse a C integer literal at the start of `text`, allowing a leading
/// `=` and whitespace, as in `NAME = 0x5E` or `#define NAME 2497`.
fn parse_leading_number(text: &str) -> Option<i32> {
    let mut rest = text.trim_start();
    if let Some(stripped) = rest.strip_prefix('=') {
        rest = stripped.trim_start();
    }
    let (negative, rest) = match rest.strip_prefix('-') {
        Some(stripped) => (true, stripped.trim_start()),
        None => (false, rest),
    };
    let (radix, digits) =
        if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            (16, hex)
        } else {
            (10, rest)
        };
    let length = digits.chars().take_while(|c| c.is_digit(radix)).count();
    if length == 0 {
        return None;
    }
    let value = i32::from_str_radix(&digits[..length], radix).ok()?;
    Some(if negative { -value } else { value })
}
