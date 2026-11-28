//! Preset XML import and export.
//!
//! The element layout matches what X-Edit and the C implementation read and
//! write: a device-specific root element with `SchemaVersion` and `xmlns`
//! attributes, then `Name` and `Params/Param/{ID,Position,Value,Name,Text}`.
//!
//! Like `write_preset_to_xml()` in `preset_xml.c`, the writer emits only the
//! name and parameter list. GeNetX sections are parsed on load (needed by the
//! GNX models) but not written back yet.

use crate::model::{Device, ModelError, ParamIndex};
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use quick_xml::{Reader, Writer};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Preset {
    pub name: String,
    pub params: Vec<PresetParam>,
    pub genetxs: Vec<Genetx>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PresetParam {
    pub id: u16,
    pub position: u8,
    pub value: u32,
}

/// GeNetX amp/cabinet blob carried by GNX preset files.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Genetx {
    pub version: String,
    pub kind: String,
    pub channel: String,
    pub name: String,
    pub data: String,
}

/// Parse an X-Edit preset file.
pub fn read_preset_xml(input: &str) -> Result<Preset, ModelError> {
    let mut reader = Reader::from_str(input);
    reader.config_mut().trim_text(true);

    let mut preset = Preset::default();
    let mut stack: Vec<String> = Vec::new();
    let mut param: Option<PresetParam> = None;
    let mut genetx: Option<Genetx> = None;
    let mut root_depth = 0usize;

    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => {
                let name = local_name(&start);
                match name.as_str() {
                    "Param" => param = Some(PresetParam::default()),
                    "GenetxModel" => genetx = Some(Genetx::default()),
                    _ => {}
                }
                if stack.is_empty() {
                    root_depth = 1;
                }
                stack.push(name);
            }
            Ok(Event::Empty(start)) => {
                // Self-closing elements carry no text; nothing to record.
                let _ = local_name(&start);
            }
            Ok(Event::Text(text)) => {
                let value = text
                    .unescape()
                    .map_err(|error| ModelError::Xml(error.to_string()))?
                    .into_owned();
                let parent = stack.last().map(String::as_str).unwrap_or_default();
                match parent {
                    "Name" if stack.len() == root_depth + 1 => preset.name = value,
                    "Name" => {
                        if let Some(genetx) = genetx.as_mut() {
                            genetx.name = value;
                        }
                    }
                    "ID" => {
                        if let Some(param) = param.as_mut() {
                            param.id = parse_number(&value, "ID")?;
                        }
                    }
                    "Position" => {
                        if let Some(param) = param.as_mut() {
                            param.position = parse_number(&value, "Position")?;
                        }
                    }
                    "Value" => {
                        if let Some(param) = param.as_mut() {
                            param.value = parse_number(&value, "Value")?;
                        }
                    }
                    "Version" => {
                        if let Some(genetx) = genetx.as_mut() {
                            genetx.version = value;
                        }
                    }
                    "Type" => {
                        if let Some(genetx) = genetx.as_mut() {
                            genetx.kind = value;
                        }
                    }
                    "Channel" => {
                        if let Some(genetx) = genetx.as_mut() {
                            genetx.channel = value;
                        }
                    }
                    "Data" => {
                        if let Some(genetx) = genetx.as_mut() {
                            genetx.data = value;
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(end)) => {
                let name = String::from_utf8_lossy(end.local_name().as_ref()).into_owned();
                stack.pop();
                match name.as_str() {
                    "Param" => {
                        if let Some(param) = param.take() {
                            preset.params.push(param);
                        }
                    }
                    "GenetxModel" => {
                        if let Some(genetx) = genetx.take() {
                            preset.genetxs.push(genetx);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => {
                if let Some(unclosed) = stack.last() {
                    return Err(ModelError::Xml(format!(
                        "unexpected end of document, <{unclosed}> is not closed"
                    )));
                }
                break;
            }
            Ok(_) => {}
            Err(error) => return Err(ModelError::Xml(error.to_string())),
        }
    }

    Ok(preset)
}

/// Serialise a preset in the same schema the C writer produces.
pub fn write_preset_xml(
    preset: &Preset,
    device: &Device,
    index: &ParamIndex,
) -> Result<String, ModelError> {
    let mut writer = Writer::new_with_indent(Vec::new(), b' ', 2);
    write_event(
        &mut writer,
        Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)),
    )?;

    let root_name = device.preset_root();
    let mut root = BytesStart::new(root_name);
    root.push_attribute(("SchemaVersion", "1.2"));
    root.push_attribute(("xmlns", "http://www.digitech.com/xml/preset"));
    write_event(&mut writer, Event::Start(root))?;

    write_element(&mut writer, "Name", &preset.name)?;
    write_event(&mut writer, Event::Start(BytesStart::new("Params")))?;

    let mut previous: Option<(u16, u8)> = None;
    for param in &preset.params {
        if previous == Some((param.id, param.position)) {
            continue; // duplicate consecutive entries are skipped, as in preset_xml.c
        }
        previous = Some((param.id, param.position));

        write_event(&mut writer, Event::Start(BytesStart::new("Param")))?;
        write_element(&mut writer, "ID", &param.id.to_string())?;
        write_element(&mut writer, "Position", &param.position.to_string())?;
        write_element(&mut writer, "Value", &param.value.to_string())?;
        if let Some((name, text)) = index.format_xml(param.id, param.position, param.value) {
            write_element(&mut writer, "Name", &name)?;
            write_element(&mut writer, "Text", &text)?;
        }
        write_event(&mut writer, Event::End(BytesEnd::new("Param")))?;
    }

    write_event(&mut writer, Event::End(BytesEnd::new("Params")))?;
    write_event(&mut writer, Event::End(BytesEnd::new(root_name)))?;

    String::from_utf8(writer.into_inner()).map_err(|error| ModelError::Xml(error.to_string()))
}

fn local_name(start: &BytesStart<'_>) -> String {
    String::from_utf8_lossy(start.local_name().as_ref()).into_owned()
}

fn parse_number<T: std::str::FromStr>(text: &str, what: &str) -> Result<T, ModelError> {
    text.trim()
        .parse()
        .map_err(|_| ModelError::Xml(format!("invalid {what}: {text:?}")))
}

fn write_element(writer: &mut Writer<Vec<u8>>, name: &str, text: &str) -> Result<(), ModelError> {
    write_event(writer, Event::Start(BytesStart::new(name)))?;
    write_event(writer, Event::Text(BytesText::new(text)))?;
    write_event(writer, Event::End(BytesEnd::new(name)))
}

fn write_event(writer: &mut Writer<Vec<u8>>, event: Event<'_>) -> Result<(), ModelError> {
    writer
        .write_event(event)
        .map_err(|error| ModelError::Xml(error.to_string()))
}
