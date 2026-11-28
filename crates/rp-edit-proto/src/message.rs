//! Typed representation of the DigiTech message set.
//!
//! [`Message::from_frame`] decodes the variants the editor actively uses into
//! typed structs and keeps everything else as [`Message::Raw`], so unknown or
//! future commands survive a decode/encode round trip unchanged.

use crate::frame::{self, Frame, Header};
use crate::value::{read_value, write_value};

/// Preset bank numbers used by the protocol.
pub const BANK_SYSTEM: u8 = crate::ids::PRESETS_SYSTEM as u8;
pub const BANK_USER: u8 = crate::ids::PRESETS_USER as u8;
pub const BANK_ARTIST: u8 = crate::ids::PRESETS_ARTIST as u8;
pub const BANK_MEDIA_CARD: u8 = crate::ids::PRESETS_MEDIA_CARD as u8;
pub const BANK_EDIT_BUFFER: u8 = crate::ids::PRESETS_EDIT_BUFFER as u8;
pub const BANK_FACTORY2: u8 = crate::ids::PRESETS_FACTORY2 as u8;
pub const BANK_EXTERNAL: u8 = crate::ids::PRESETS_EXTERNAL as u8;

/// Device notification codes carried by `RECEIVE_DEVICE_NOTIFICATION`.
pub const NOTIFY_PRESET_LOADED: u8 = crate::ids::NOTIFY_PRESET_LOADED as u8;
pub const NOTIFY_PRESET_STORED: u8 = crate::ids::NOTIFY_PRESET_STORED as u8;
pub const NOTIFY_MODIFIER_GROUP_CHANGED: u8 = crate::ids::NOTIFY_MODIFIER_GROUP_CHANGED as u8;
pub const NOTIFY_PRESET_MOVED: u8 = crate::ids::NOTIFY_PRESET_MOVED as u8;
pub const NOTIFY_OBJECT_MOVED: u8 = crate::ids::NOTIFY_OBJECT_MOVED as u8;
pub const NOTIFY_OBJECT_RENAMED: u8 = crate::ids::NOTIFY_OBJECT_RENAMED as u8;
pub const NOTIFY_MEDIA_CARD_PRESENT_CHANGED: u8 =
    crate::ids::NOTIFY_MEDIA_CARD_PRESENT_CHANGED as u8;
pub const NOTIFY_ALL_GLOBALS_CHANGED: u8 = crate::ids::NOTIFY_ALL_GLOBALS_CHANGED as u8;
pub const NOTIFY_PRESET_INDEX_TABLE_CHANGED: u8 =
    crate::ids::NOTIFY_PRESET_INDEX_TABLE_CHANGED as u8;
pub const NOTIFY_PRESET_RENAMED: u8 = crate::ids::NOTIFY_PRESET_RENAMED as u8;

/// Procedure byte (the message ID) of a frame.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MessageId {
    RequestWhoAmI = 0x01,
    ReceiveWhoAmI = 0x02,

    RequestDeviceConfiguration = 0x08,
    ReceiveDeviceConfiguration = 0x09,

    RequestGlobalParameters = 0x10,
    ReceiveGlobalParameters = 0x11,

    RequestBulkDump = 0x18,
    ReceiveBulkDumpStart = 0x19,
    ReceiveBulkDumpEnd = 0x1B,

    RequestPresetNames = 0x21,
    ReceivePresetNames = 0x22,

    RequestPresetName = 0x28,
    ReceivePresetName = 0x29,

    RequestPreset = 0x2A,
    ReceivePresetStart = 0x2B,
    ReceivePresetEnd = 0x2C,
    ReceivePresetParameters = 0x2D,

    LoadEditBufferPreset = 0x38,
    MovePreset = 0x39,

    RequestModifierLinkableList = 0x3A,
    ReceiveModifierLinkableList = 0x3B,

    RequestParameterValue = 0x40,
    ReceiveParameterValue = 0x41,

    RequestObjectNames = 0x50,
    ReceiveObjectNames = 0x51,
    RequestObjectName = 0x52,
    ReceiveObjectName = 0x53,
    RequestObject = 0x54,
    ReceiveObject = 0x55,
    MoveObject = 0x56,
    DeleteObject = 0x57,
    RequestTable = 0x5A,
    ReceiveTable = 0x5B,

    ReceiveDeviceNotification = 0x70,

    Ack = 0x7E,
    Nack = 0x7F,
}

impl MessageId {
    pub fn from_byte(byte: u8) -> Option<Self> {
        Some(match byte {
            0x01 => Self::RequestWhoAmI,
            0x02 => Self::ReceiveWhoAmI,
            0x08 => Self::RequestDeviceConfiguration,
            0x09 => Self::ReceiveDeviceConfiguration,
            0x10 => Self::RequestGlobalParameters,
            0x11 => Self::ReceiveGlobalParameters,
            0x18 => Self::RequestBulkDump,
            0x19 => Self::ReceiveBulkDumpStart,
            0x1B => Self::ReceiveBulkDumpEnd,
            0x21 => Self::RequestPresetNames,
            0x22 => Self::ReceivePresetNames,
            0x28 => Self::RequestPresetName,
            0x29 => Self::ReceivePresetName,
            0x2A => Self::RequestPreset,
            0x2B => Self::ReceivePresetStart,
            0x2C => Self::ReceivePresetEnd,
            0x2D => Self::ReceivePresetParameters,
            0x38 => Self::LoadEditBufferPreset,
            0x39 => Self::MovePreset,
            0x3A => Self::RequestModifierLinkableList,
            0x3B => Self::ReceiveModifierLinkableList,
            0x40 => Self::RequestParameterValue,
            0x41 => Self::ReceiveParameterValue,
            0x50 => Self::RequestObjectNames,
            0x51 => Self::ReceiveObjectNames,
            0x52 => Self::RequestObjectName,
            0x53 => Self::ReceiveObjectName,
            0x54 => Self::RequestObject,
            0x55 => Self::ReceiveObject,
            0x56 => Self::MoveObject,
            0x57 => Self::DeleteObject,
            0x5A => Self::RequestTable,
            0x5B => Self::ReceiveTable,
            0x70 => Self::ReceiveDeviceNotification,
            0x7E => Self::Ack,
            0x7F => Self::Nack,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::RequestWhoAmI => "REQUEST_WHO_AM_I",
            Self::ReceiveWhoAmI => "RECEIVE_WHO_AM_I",
            Self::RequestDeviceConfiguration => "REQUEST_DEVICE_CONFIGURATION",
            Self::ReceiveDeviceConfiguration => "RECEIVE_DEVICE_CONFIGURATION",
            Self::RequestGlobalParameters => "REQUEST_GLOBAL_PARAMETERS",
            Self::ReceiveGlobalParameters => "RECEIVE_GLOBAL_PARAMETERS",
            Self::RequestBulkDump => "REQUEST_BULK_DUMP",
            Self::ReceiveBulkDumpStart => "RECEIVE_BULK_DUMP_START",
            Self::ReceiveBulkDumpEnd => "RECEIVE_BULK_DUMP_END",
            Self::RequestPresetNames => "REQUEST_PRESET_NAMES",
            Self::ReceivePresetNames => "RECEIVE_PRESET_NAMES",
            Self::RequestPresetName => "REQUEST_PRESET_NAME",
            Self::ReceivePresetName => "RECEIVE_PRESET_NAME",
            Self::RequestPreset => "REQUEST_PRESET",
            Self::ReceivePresetStart => "RECEIVE_PRESET_START",
            Self::ReceivePresetEnd => "RECEIVE_PRESET_END",
            Self::ReceivePresetParameters => "RECEIVE_PRESET_PARAMETERS",
            Self::LoadEditBufferPreset => "LOAD_EDIT_BUFFER_PRESET",
            Self::MovePreset => "MOVE_PRESET",
            Self::RequestModifierLinkableList => "REQUEST_MODIFIER_LINKABLE_LIST",
            Self::ReceiveModifierLinkableList => "RECEIVE_MODIFIER_LINKABLE_LIST",
            Self::RequestParameterValue => "REQUEST_PARAMETER_VALUE",
            Self::ReceiveParameterValue => "RECEIVE_PARAMETER_VALUE",
            Self::RequestObjectNames => "REQUEST_OBJECT_NAMES",
            Self::ReceiveObjectNames => "RECEIVE_OBJECT_NAMES",
            Self::RequestObjectName => "REQUEST_OBJECT_NAME",
            Self::ReceiveObjectName => "RECEIVE_OBJECT_NAME",
            Self::RequestObject => "REQUEST_OBJECT",
            Self::ReceiveObject => "RECEIVE_OBJECT",
            Self::MoveObject => "MOVE_OBJECT",
            Self::DeleteObject => "DELETE_OBJECT",
            Self::RequestTable => "REQUEST_TABLE",
            Self::ReceiveTable => "RECEIVE_TABLE",
            Self::ReceiveDeviceNotification => "RECEIVE_DEVICE_NOTIFICATION",
            Self::Ack => "ACK",
            Self::Nack => "NACK",
        }
    }
}

impl TryFrom<u8> for MessageId {
    type Error = u8;

    fn try_from(byte: u8) -> Result<Self, Self::Error> {
        Self::from_byte(byte).ok_or(byte)
    }
}

/// One parameter: effect/global ID, position in the signal chain, and value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Param {
    pub id: u16,
    pub position: u8,
    pub value: u32,
}

impl Param {
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push((self.id >> 8) as u8);
        out.push(self.id as u8);
        out.push(self.position);
        write_value(out, self.value);
    }

    pub fn decode(bytes: &[u8], offset: &mut usize) -> Option<Self> {
        if *offset + 3 > bytes.len() {
            return None;
        }
        let id = u16::from_be_bytes([bytes[*offset], bytes[*offset + 1]]);
        let position = bytes[*offset + 2];
        *offset += 3;
        let value = read_value(bytes, offset)?;
        Some(Self {
            id,
            position,
            value,
        })
    }
}

/// Entry of the modifier linkable list (expression pedal / LFO assignment).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Linkable {
    pub id: u16,
    pub position: u8,
}

/// Device configuration reply contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceConfiguration {
    pub os_major: u8,
    /// Raw BCD byte; use [`Self::os_minor`] for the decimal value.
    pub os_minor_bcd: u8,
    pub cpu_major: u8,
    pub cpu_minor: u8,
    pub protocol_version: u8,
    pub active_bank: u8,
    pub active_preset: u8,
    pub media_card: Option<u8>,
    pub extra: Vec<u8>,
}

impl DeviceConfiguration {
    pub fn os_minor(&self) -> u8 {
        (self.os_minor_bcd >> 4) * 10 + (self.os_minor_bcd & 0x0F)
    }
}

/// Asynchronous notification sent by the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notification {
    PresetMoved {
        source_bank: u8,
        source_index: u8,
        dest_bank: u8,
        dest_index: u8,
    },
    ModifierGroupChanged {
        group_id: u16,
    },
    Other {
        code: u8,
        data: Vec<u8>,
    },
}

/// Decoded protocol message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    WhoAmIRequest {
        device_id: u8,
        family_id: u8,
        product_id: u8,
    },
    WhoAmI {
        device_id: u8,
        family_id: u8,
        product_id: u8,
        protocol: Vec<u8>,
    },
    DeviceConfiguration(DeviceConfiguration),
    GlobalParameters(Vec<Param>),
    ParameterValue(Param),
    RequestParameter {
        id: u16,
        position: u8,
    },
    ModifierLinkableList {
        group_id: u16,
        entries: Vec<Linkable>,
    },
    PresetNames {
        bank: u8,
        names: Vec<String>,
    },
    RequestPresetNames {
        bank: u8,
    },
    RequestPreset {
        bank: u8,
        index: u8,
    },
    PresetStart {
        bank: u8,
        index: u8,
        name: String,
        modified: bool,
        message_count: u8,
    },
    PresetParameters(Vec<Param>),
    PresetEnd,
    MovePreset {
        source_bank: u8,
        source_index: u8,
        dest_bank: u8,
        dest_index: u8,
        name: Option<String>,
        load: bool,
    },
    BulkDumpStart {
        count: u16,
    },
    BulkDumpEnd,
    DeviceNotification(Notification),
    Ack,
    Nack,
    Raw {
        procedure: u8,
        payload: Vec<u8>,
    },
}

impl Message {
    /// Procedure byte to put in the frame header.
    pub fn procedure_byte(&self) -> u8 {
        let id = match self {
            Self::WhoAmIRequest { .. } => MessageId::RequestWhoAmI,
            Self::WhoAmI { .. } => MessageId::ReceiveWhoAmI,
            Self::DeviceConfiguration(_) => MessageId::ReceiveDeviceConfiguration,
            Self::GlobalParameters(_) => MessageId::ReceiveGlobalParameters,
            Self::ParameterValue(_) => MessageId::ReceiveParameterValue,
            Self::RequestParameter { .. } => MessageId::RequestParameterValue,
            Self::ModifierLinkableList { .. } => MessageId::ReceiveModifierLinkableList,
            Self::PresetNames { .. } => MessageId::ReceivePresetNames,
            Self::RequestPresetNames { .. } => MessageId::RequestPresetNames,
            Self::RequestPreset { .. } => MessageId::RequestPreset,
            Self::PresetStart { .. } => MessageId::ReceivePresetStart,
            Self::PresetParameters(_) => MessageId::ReceivePresetParameters,
            Self::PresetEnd => MessageId::ReceivePresetEnd,
            Self::MovePreset { .. } => MessageId::MovePreset,
            Self::BulkDumpStart { .. } => MessageId::ReceiveBulkDumpStart,
            Self::BulkDumpEnd => MessageId::ReceiveBulkDumpEnd,
            Self::DeviceNotification(_) => MessageId::ReceiveDeviceNotification,
            Self::Ack => MessageId::Ack,
            Self::Nack => MessageId::Nack,
            Self::Raw { procedure, .. } => return *procedure,
        };
        id as u8
    }

    /// Unpacked payload bytes for this message.
    pub fn payload(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::WhoAmIRequest {
                device_id,
                family_id,
                product_id,
            } => out.extend_from_slice(&[*device_id, *family_id, *product_id]),
            Self::WhoAmI {
                device_id,
                family_id,
                product_id,
                protocol,
            } => {
                out.extend_from_slice(&[*device_id, *family_id, *product_id]);
                out.extend_from_slice(protocol);
            }
            Self::DeviceConfiguration(config) => {
                out.extend_from_slice(&[
                    config.os_major,
                    config.os_minor_bcd,
                    config.cpu_major,
                    config.cpu_minor,
                    config.protocol_version,
                    config.active_bank,
                    config.active_preset,
                ]);
                if let Some(media_card) = config.media_card {
                    out.push(media_card);
                }
                out.extend_from_slice(&config.extra);
            }
            Self::GlobalParameters(params) | Self::PresetParameters(params) => {
                if matches!(self, Self::GlobalParameters(_)) {
                    out.push(0);
                    out.push(params.len().min(0xFF) as u8);
                } else {
                    let len = params.len().min(u16::MAX as usize) as u16;
                    out.extend_from_slice(&len.to_be_bytes());
                }
                for param in params {
                    param.encode(&mut out);
                }
            }
            Self::ParameterValue(param) => param.encode(&mut out),
            Self::RequestParameter { id, position } => {
                out.extend_from_slice(&id.to_be_bytes());
                out.push(*position);
            }
            Self::ModifierLinkableList { group_id, entries } => {
                out.extend_from_slice(&group_id.to_be_bytes());
                out.extend_from_slice(&(entries.len().min(u16::MAX as usize) as u16).to_be_bytes());
                for entry in entries {
                    out.extend_from_slice(&entry.id.to_be_bytes());
                    out.push(entry.position);
                }
            }
            Self::PresetNames { bank, names } => {
                out.push(*bank);
                out.push(names.len().min(0xFF) as u8);
                for name in names {
                    out.extend_from_slice(name.as_bytes());
                    out.push(0);
                }
            }
            Self::RequestPresetNames { bank } => out.push(*bank),
            Self::RequestPreset { bank, index } => out.extend_from_slice(&[*bank, *index]),
            Self::PresetStart {
                bank,
                index,
                name,
                modified,
                message_count,
            } => {
                out.extend_from_slice(&[*bank, *index]);
                out.extend_from_slice(name.as_bytes());
                out.push(0);
                out.push(u8::from(*modified));
                out.push(*message_count);
            }
            Self::PresetEnd | Self::BulkDumpEnd | Self::Ack | Self::Nack => {}
            Self::MovePreset {
                source_bank,
                source_index,
                dest_bank,
                dest_index,
                name,
                load,
            } => {
                out.extend_from_slice(&[*source_bank, *source_index, *dest_bank, *dest_index]);
                match name {
                    Some(name) => {
                        out.extend_from_slice(name.as_bytes());
                        out.push(0);
                    }
                    None => out.push(0),
                }
                out.push(u8::from(*load));
            }
            Self::BulkDumpStart { count } => out.extend_from_slice(&count.to_be_bytes()),
            Self::DeviceNotification(notification) => match notification {
                Notification::PresetMoved {
                    source_bank,
                    source_index,
                    dest_bank,
                    dest_index,
                } => out.extend_from_slice(&[
                    NOTIFY_PRESET_MOVED,
                    *source_bank,
                    *source_index,
                    *dest_bank,
                    *dest_index,
                ]),
                Notification::ModifierGroupChanged { group_id } => {
                    out.push(NOTIFY_MODIFIER_GROUP_CHANGED);
                    out.extend_from_slice(&group_id.to_be_bytes());
                }
                Notification::Other { code, data } => {
                    out.push(*code);
                    out.extend_from_slice(data);
                }
            },
            Self::Raw { payload, .. } => out.extend_from_slice(payload),
        }
        out
    }

    /// Encode this message into a complete SysEx frame.
    pub fn to_frame(&self, header: Header) -> Vec<u8> {
        frame::encode(header, self.procedure_byte(), &self.payload())
    }

    /// Decode a frame into a typed message, falling back to [`Message::Raw`].
    pub fn from_frame(frame: Frame) -> Self {
        let id = MessageId::from_byte(frame.procedure);
        let decoded = (|| -> Option<Self> {
            let id = id?;
            Some(match id {
                MessageId::RequestWhoAmI => decode_who_am_i_request(&frame.payload)?,
                MessageId::ReceiveWhoAmI => decode_who_am_i(&frame.payload)?,
                MessageId::ReceiveDeviceConfiguration => {
                    decode_device_configuration(&frame.payload)?
                }
                MessageId::ReceiveGlobalParameters => decode_global_parameters(&frame.payload)?,
                MessageId::ReceiveParameterValue => decode_parameter_value(&frame.payload)?,
                MessageId::RequestParameterValue => decode_request_parameter(&frame.payload)?,
                MessageId::ReceiveModifierLinkableList => {
                    decode_modifier_linkable_list(&frame.payload)?
                }
                MessageId::ReceivePresetNames => decode_preset_names(&frame.payload)?,
                MessageId::RequestPresetNames => Self::RequestPresetNames {
                    bank: *frame.payload.first()?,
                },
                MessageId::RequestPreset => Self::RequestPreset {
                    bank: *frame.payload.first()?,
                    index: *frame.payload.get(1)?,
                },
                MessageId::ReceivePresetStart => decode_preset_start(&frame.payload)?,
                MessageId::ReceivePresetParameters => decode_preset_parameters(&frame.payload)?,
                MessageId::ReceivePresetEnd => Self::PresetEnd,
                MessageId::MovePreset => decode_move_preset(&frame.payload)?,
                MessageId::ReceiveBulkDumpStart => decode_bulk_dump_start(&frame.payload)?,
                MessageId::ReceiveBulkDumpEnd => Self::BulkDumpEnd,
                MessageId::ReceiveDeviceNotification => decode_device_notification(&frame.payload)?,
                MessageId::Ack => Self::Ack,
                MessageId::Nack => Self::Nack,
                // Requests we do not model, GeNetX objects, and anything newer.
                _ => return None,
            })
        })();

        decoded.unwrap_or(Self::Raw {
            procedure: frame.procedure,
            payload: frame.payload,
        })
    }
}

fn decode_who_am_i(payload: &[u8]) -> Option<Message> {
    if payload.len() < 3 {
        return None;
    }
    Some(Message::WhoAmI {
        device_id: payload[0],
        family_id: payload[1],
        product_id: payload[2],
        protocol: payload[3..].to_vec(),
    })
}

fn decode_who_am_i_request(payload: &[u8]) -> Option<Message> {
    if payload.len() < 3 {
        return None;
    }
    Some(Message::WhoAmIRequest {
        device_id: payload[0],
        family_id: payload[1],
        product_id: payload[2],
    })
}

fn decode_device_configuration(payload: &[u8]) -> Option<Message> {
    if payload.len() < 7 {
        return None;
    }
    Some(Message::DeviceConfiguration(DeviceConfiguration {
        os_major: payload[0],
        os_minor_bcd: payload[1],
        cpu_major: payload[2],
        cpu_minor: payload[3],
        protocol_version: payload[4],
        active_bank: payload[5],
        active_preset: payload[6],
        media_card: payload.get(7).copied(),
        extra: payload.get(8..).unwrap_or_default().to_vec(),
    }))
}

fn decode_global_parameters(payload: &[u8]) -> Option<Message> {
    let count = *payload.get(1)? as usize;
    let mut offset = 2;
    let mut params = Vec::new();
    while offset < payload.len() && params.len() < count {
        params.push(Param::decode(payload, &mut offset)?);
    }
    Some(Message::GlobalParameters(params))
}

fn decode_parameter_value(payload: &[u8]) -> Option<Message> {
    let mut offset = 0;
    Param::decode(payload, &mut offset).map(Message::ParameterValue)
}

fn decode_request_parameter(payload: &[u8]) -> Option<Message> {
    if payload.len() < 3 {
        return None;
    }
    Some(Message::RequestParameter {
        id: u16::from_be_bytes([payload[0], payload[1]]),
        position: payload[2],
    })
}

fn decode_modifier_linkable_list(payload: &[u8]) -> Option<Message> {
    if payload.len() < 4 {
        return None;
    }
    let group_id = u16::from_be_bytes([payload[0], payload[1]]);
    let count = u16::from_be_bytes([payload[2], payload[3]]) as usize;
    let mut entries = Vec::with_capacity(count);
    let mut offset = 4;
    while entries.len() < count && offset + 3 <= payload.len() {
        entries.push(Linkable {
            id: u16::from_be_bytes([payload[offset], payload[offset + 1]]),
            position: payload[offset + 2],
        });
        offset += 3;
    }
    Some(Message::ModifierLinkableList { group_id, entries })
}

fn decode_preset_names(payload: &[u8]) -> Option<Message> {
    let bank = *payload.first()?;
    let count = *payload.get(1)? as usize;
    let mut names = Vec::new();
    let mut start = 2;
    for index in 2..payload.len() {
        if payload[index] == 0 && names.len() < count {
            names.push(String::from_utf8_lossy(&payload[start..index]).into_owned());
            start = index + 1;
        }
    }
    Some(Message::PresetNames { bank, names })
}

fn decode_preset_start(payload: &[u8]) -> Option<Message> {
    if payload.len() < 5 {
        return None;
    }
    let bank = payload[0];
    let index = payload[1];
    let rest = &payload[2..];
    let terminator = rest.iter().position(|byte| *byte == 0)?;
    let name = String::from_utf8_lossy(&rest[..terminator]).into_owned();
    Some(Message::PresetStart {
        bank,
        index,
        name,
        modified: *rest.get(terminator + 1)? != 0,
        message_count: *rest.get(terminator + 2)?,
    })
}

fn decode_preset_parameters(payload: &[u8]) -> Option<Message> {
    if payload.len() < 2 {
        return None;
    }
    let count = u16::from_be_bytes([payload[0], payload[1]]) as usize;
    let mut offset = 2;
    let mut params = Vec::with_capacity(count);
    while params.len() < count && offset < payload.len() {
        params.push(Param::decode(payload, &mut offset)?);
    }
    Some(Message::PresetParameters(params))
}

fn decode_move_preset(payload: &[u8]) -> Option<Message> {
    if payload.len() < 5 {
        return None;
    }
    let (name, offset) = if payload[4] == 0 {
        (None, 5)
    } else {
        let terminator = payload[4..].iter().position(|byte| *byte == 0)? + 4;
        (
            Some(String::from_utf8_lossy(&payload[4..terminator]).into_owned()),
            terminator + 1,
        )
    };
    let load = *payload.get(offset)? != 0;
    Some(Message::MovePreset {
        source_bank: payload[0],
        source_index: payload[1],
        dest_bank: payload[2],
        dest_index: payload[3],
        name,
        load,
    })
}

fn decode_bulk_dump_start(payload: &[u8]) -> Option<Message> {
    if payload.len() < 2 {
        return None;
    }
    Some(Message::BulkDumpStart {
        count: u16::from_be_bytes([payload[0], payload[1]]),
    })
}

fn decode_device_notification(payload: &[u8]) -> Option<Message> {
    let code = *payload.first()?;
    let notification = match code {
        NOTIFY_PRESET_MOVED if payload.len() >= 5 => Notification::PresetMoved {
            source_bank: payload[1],
            source_index: payload[2],
            dest_bank: payload[3],
            dest_index: payload[4],
        },
        NOTIFY_MODIFIER_GROUP_CHANGED if payload.len() >= 3 => Notification::ModifierGroupChanged {
            group_id: u16::from_be_bytes([payload[1], payload[2]]),
        },
        _ => Notification::Other {
            code,
            data: payload[1..].to_vec(),
        },
    };
    Some(Message::DeviceNotification(notification))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: Header = Header {
        device_id: 0x00,
        family_id: 0x5E,
        product_id: 0x02,
    };

    fn round_trip(message: Message) {
        let frame_bytes = message.to_frame(HEADER);
        let frame = frame::decode(&frame_bytes).expect("valid frame");
        assert_eq!(frame.header, HEADER);
        assert_eq!(Message::from_frame(frame), message);
    }

    #[test]
    fn hacking_example_is_a_parameter_value() {
        // See HACKING; the 0x07 nibble in the USB-MIDI capture is the packet
        // code index, not MIDI data, so the parameter value here is 0.
        let sys_ex = [
            0xF0, 0x00, 0x00, 0x10, 0x00, 0x5E, 0x02, 0x41, 0x00, 0x30, 0x09, 0x00, 0x00, 0x34,
            0xF7,
        ];
        let frame = frame::decode(&sys_ex).expect("valid frame");
        assert_eq!(
            Message::from_frame(frame),
            Message::ParameterValue(Param {
                id: 0x3009,
                position: 0,
                value: 0,
            })
        );
    }

    #[test]
    fn round_trips_all_typed_variants() {
        let messages = vec![
            Message::WhoAmIRequest {
                device_id: 0x7F,
                family_id: 0x7F,
                product_id: 0x7F,
            },
            Message::WhoAmI {
                device_id: 0x00,
                family_id: 0x5E,
                product_id: 0x02,
                protocol: vec![0x01, 0x02],
            },
            Message::DeviceConfiguration(DeviceConfiguration {
                os_major: 1,
                os_minor_bcd: 0x23,
                cpu_major: 2,
                cpu_minor: 3,
                protocol_version: 2,
                active_bank: 1,
                active_preset: 7,
                media_card: Some(1),
                extra: vec![],
            }),
            Message::GlobalParameters(vec![Param {
                id: 12288,
                position: 0,
                value: 440,
            }]),
            Message::ParameterValue(Param {
                id: 2497,
                position: 8,
                value: 99,
            }),
            Message::RequestParameter {
                id: 2497,
                position: 8,
            },
            Message::ModifierLinkableList {
                group_id: 0x0001,
                entries: vec![
                    Linkable {
                        id: 2497,
                        position: 8,
                    },
                    Linkable {
                        id: 1856,
                        position: 15,
                    },
                ],
            },
            Message::PresetNames {
                bank: BANK_USER,
                names: vec!["Clean".into(), "Crunch".into()],
            },
            Message::RequestPresetNames { bank: BANK_USER },
            Message::RequestPreset {
                bank: BANK_EDIT_BUFFER,
                index: 0,
            },
            Message::PresetStart {
                bank: BANK_EDIT_BUFFER,
                index: 0,
                name: "My Preset".into(),
                modified: false,
                message_count: 2,
            },
            Message::PresetParameters(vec![
                Param {
                    id: 2497,
                    position: 8,
                    value: 0x80,
                },
                Param {
                    id: 2626,
                    position: 18,
                    value: 99,
                },
            ]),
            Message::PresetEnd,
            Message::MovePreset {
                source_bank: BANK_USER,
                source_index: 3,
                dest_bank: BANK_EDIT_BUFFER,
                dest_index: 0,
                name: None,
                load: true,
            },
            Message::MovePreset {
                source_bank: BANK_EDIT_BUFFER,
                source_index: 0,
                dest_bank: BANK_USER,
                dest_index: 4,
                name: Some("Stored".into()),
                load: true,
            },
            Message::BulkDumpStart { count: 258 },
            Message::BulkDumpEnd,
            Message::DeviceNotification(Notification::PresetMoved {
                source_bank: BANK_USER,
                source_index: 3,
                dest_bank: BANK_EDIT_BUFFER,
                dest_index: 0,
            }),
            Message::DeviceNotification(Notification::ModifierGroupChanged { group_id: 0x1234 }),
            Message::DeviceNotification(Notification::Other {
                code: NOTIFY_ALL_GLOBALS_CHANGED,
                data: vec![0xAB],
            }),
            Message::Ack,
            Message::Nack,
            Message::Raw {
                procedure: 0x55,
                payload: vec![0x01, 0x00, 0x80, 0xFF],
            },
        ];
        for message in messages {
            round_trip(message);
        }
    }

    #[test]
    fn parameter_width_boundaries_survive_frames() {
        for value in [0, 1, 0x7F, 0x80, 0x3FFF, 0x4000, 0xFFFF, 0x10FFFF] {
            round_trip(Message::ParameterValue(Param {
                id: u16::MAX,
                position: 0xFF,
                value,
            }));
        }
    }

    #[test]
    fn unknown_procedure_is_preserved_as_raw() {
        let frame = Frame {
            header: HEADER,
            procedure: 0x99,
            payload: vec![0x10, 0x20, 0x30],
        };
        assert_eq!(
            Message::from_frame(frame),
            Message::Raw {
                procedure: 0x99,
                payload: vec![0x10, 0x20, 0x30],
            }
        );
    }
}
