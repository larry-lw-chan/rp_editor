# rp-edit-proto architecture

`rp-edit-proto` is the byte-level foundation of the workspace. It knows how
DigiTech RP/GNX SysEx frames are framed, checksummed, packed and interpreted as
typed messages, but it knows nothing about MIDI ports, devices, presets or the
GUI. The crate is pure Rust and has no platform dependencies; its only dependency
is `thiserror`.

The same crate also owns the generated numeric ID registry (`ids.rs`) that is
shared by the model, MIDI service, GUI and CLI.

## Position in the workspace

```text
rp-edit-proto
├── rp-edit-model   (uses ids and Param/Position constants)
├── rp-edit-midi    (uses frame/message/ids)
├── rp-edit-app     (uses ids, message bank constants, Param)
└── rp-edit-cli     (uses ids, Param, message IDs)
```

The crate has no knowledge of `Device`, `EffectList`, parameter ranges or
presets. Those live in [`rp-edit-model`](../rp-edit-model/Architecture.md).

## Source map

| File | Responsibility |
| --- | --- |
| [`src/lib.rs`](src/lib.rs) | Public re-exports and `ProtoError`. |
| [`src/frame.rs`](src/frame.rs) | `Header`, `Frame`, frame encode/decode, XOR checksum, 7-bit packing. |
| [`src/message.rs`](src/message.rs) | `MessageId`, `Message`, `Param`, `Linkable`, `DeviceConfiguration`, `Notification`, typed payload encode/decode. |
| [`src/value.rs`](src/value.rs) | DigiTech variable-length integer encoding used inside a payload. |
| [`src/ids.rs`](src/ids.rs) | Generated constants, `NAMES` registry and `lookup` (currently 869 constants). |
| [`tests/ids_match_header.rs`](tests/ids_match_header.rs) | Header-sync and registry-order integration tests. |

## Wire format

A complete DigiTech SysEx frame is:

```text
F0  00 00 10  device  family  product  procedure  packed payload  checksum  F7
│   │         │                                         │           │        │
│   │         │                                         │           │        └ SysEx end
│   │         │                                         │           └ XOR of every byte after F0
│   │         │                                         └ 7-bit packed payload
│   │         └ DigiTech manufacturer ID (00 00 10)
│   └ SysEx start
└ MIDI system exclusive
```

`MANUFACTURER_ID` is `[0x00, 0x00, 0x10]`. The four addressing/command bytes are
the device ID, family ID, product ID and procedure ID. The procedure byte is the
message type (`0x41` is a parameter-value reply, `0x2D` preset parameters, etc.).

### Checksum

[`checksum`](src/frame.rs) XORs every byte after `F0`:

```rust
bytes.iter().fold(0u8, |acc, byte| acc ^ byte)
```

`encode` appends that value before `F7`; `decode` recomputes it over the body and
returns `ProtoError::BadChecksum` on mismatch.

### 7-bit packing

MIDI data bytes may not have bit 7 set. [`pack`](src/frame.rs) processes the
unpacked payload in groups of seven bytes. Each group is preceded by one status
byte whose bits are the high bits of the seven following bytes; the data bytes
carry their low seven bits. The last group may be partial.

```text
unpacked:  b0       b1       ... b6
packed:    status   b0&7F    ... b6&7F
            bit0=b0.7 bit1=b1.7 ... bit6=b6.7
```

`unpack` reverses this. `Frame.payload` is always the unpacked form, so later
layers see ordinary bytes and never deal with packing. [`value.rs`](src/value.rs)
then encodes multi-byte values inside that unpacked payload:

- values `0x00..=0x7F` are one byte;
- larger values are `length | 0x80` followed by `length` big-endian bytes;
- `0x80..=0xFF` still need a length prefix, so `0x80` becomes `82 00 80`.

`read_value` returns `None` for a truncated value; `write_value` always produces
a complete encoding.

## Typed message model

[`src/message.rs`](src/message.rs) defines the message set the editor actively
uses. `MessageId` mirrors the procedure byte and has a `name()` used in
diagnostics and timeout errors.

The main variants and their request/reply relationships are:

| Reply/request | Procedure | Purpose |
| --- | --- | --- |
| `WhoAmI` / `WhoAmIRequest` | `0x02` / `0x01` | Identity handshake (device, family, product, protocol bytes). |
| `DeviceConfiguration` | `0x09` | OS/CPU version, protocol version, active bank/preset, media-card flag. |
| `GlobalParameters` | `0x11` | Global parameter list (tuning, USB mix, stomp mode, …). |
| `ParameterValue` | `0x41` | One parameter value; also used for unsolicited changes. |
| `RequestParameter` | `0x40` | Read one `(id, position)`. |
| `ModifierLinkableList` | `0x3B` | Parameters assignable to expression pedal/LFOs. |
| `PresetNames` / `RequestPresetNames` | `0x22` / `0x21` | Null-terminated preset names for a bank. |
| `PresetStart`, `PresetParameters`, `PresetEnd` | `0x2B`, `0x2D`, `0x2C` | Download/upload of the edit buffer. |
| `MovePreset` | `0x39` | Load a preset into the edit buffer or store the edit buffer. |
| `BulkDumpStart` / `BulkDumpEnd` | `0x19` / `0x1B` | Bulk transfer boundaries (not actively used by the GUI). |
| `DeviceNotification` | `0x70` | Asynchronous preset/move/modifier notifications. |
| `Ack` / `Nack` | `0x7E` / `0x7F` | Command acceptance/rejection. |

`Param { id: u16, position: u8, value: u32 }` is the common parameter unit. Its
wire encoding is two big-endian ID bytes, one position byte and a variable-length
value.

`Notification` is typed only for the notifications the editor needs
(`PresetMoved`, `ModifierGroupChanged`). All other notification codes are kept in
`Notification::Other { code, data }` so they are not lost.

### Decode strategy and raw fallback

`Message::from_frame` tries to decode the procedure into a typed variant. Each
decoder returns `Option`; a short or malformed payload falls back to
`Message::Raw { procedure, payload }` rather than producing a hard error. This
has two benefits:

- unknown/new procedures round-trip unchanged through `from_frame` →
  `procedure_byte`/`payload` → `to_frame`;
- malformed but complete frames are still preserved for diagnostics.

`Message::payload()` is the inverse of the per-variant decoders. The typed
round-trip is exercised for every variant, including multi-byte parameter values
and the archived HACKING capture.

`DeviceConfiguration::os_minor()` converts the BCD minor-version byte to a
decimal number; `media_card` is optional because older replies end before it.

## Generated IDs

[`src/ids.rs`](src/ids.rs) is generated from the archived C headers by
[`tools/gen_ids.py`](../../tools/gen_ids.py). The generator parses
`#define`/`enum` values from [`reference/gdigi.h`](../../reference/gdigi.h) and
[`reference/effects.h`](../../reference/effects.h), resolves simple C integer expressions and
writes sorted `pub const` entries plus a sorted `NAMES: &[(&str, i32)]` and
`lookup(name)`.

The generated file is committed; the Rust build never parses C. The integration
test [`ids_match_header.rs`](tests/ids_match_header.rs) re-reads the headers and
checks a representative sample (including negative sentinels and packed values),
and asserts that `NAMES` is sorted and unique. `python3 tools/gen_ids.py --check`
is part of the project verification checklist.

## Error model

`ProtoError` covers the failures the frame layer can report:

- `TooShort` — fewer bytes than a minimal frame;
- `NotSysEx` — missing `F0`/`F7`;
- `BadManufacturer` — not a DigiTech frame;
- `BadChecksum` — checksum mismatch.

Message decoding itself intentionally does not use `ProtoError`; unknown or
malformed payloads become `Message::Raw`.

## Design constraints and boundaries

- The crate operates on complete frames. MIDI byte-stream fragmentation and
  active-sensing filtering belong to `rp-edit-midi`'s transports.
- Values are `u32` because some DigiTech parameters are larger than 16 bits and
  the variable-length encoding supports it.
- The ID registry is generated, never hand-maintained; changing constants means
  changing the archived headers or the generator and rerunning the check.
- GNX GeNetX object/table messages are not typed here yet. They remain `Raw` when
  encountered.
- The crate has no logging, no threading and no filesystem access.

## Testing

| Suite | Count | Coverage |
| --- | --- | --- |
| Unit tests in `frame.rs` | 4 | HACKING frame decode, high-byte round-trip, bad checksum, partial packing groups. |
| Unit tests in `message.rs` | 4 | HACKING parameter decode, all typed variants round-trip, value-width boundaries, unknown-procedure raw preservation. |
| Unit tests in `value.rs` | 4 | 7-bit single bytes, length-prefixed values, boundary round-trips, truncated input. |
| Integration | 2 | Generated IDs match the C headers; registry sorted/unique. |

Run with:

```sh
cargo test -p rp-edit-proto
python3 tools/gen_ids.py --check
```

## Extending the protocol layer

To add a typed message:

1. Add the procedure to `MessageId` (and its `from_byte`/`name` arms).
2. Add a `Message` variant and arms in `procedure_byte()` and `payload()`.
3. Write a decoder returning `Option<Message>` and call it from `from_frame`.
4. Add a round-trip case to the `round_trips_all_typed_variants` table.
5. If the procedure/ID is new to the device, add it to the archived header and
   regenerate `ids.rs`.

If the message is not needed by the editor, leaving it as `Message::Raw` is the
preferred approach; raw messages are preserved across re-encoding.
