//! Preset XML must round-trip and match the schema used by X-Edit / the C app.

use rp_edit_model::{read_preset_xml, write_preset_xml, Model, Preset, PresetParam};

const FIXTURE: &str = include_str!("fixtures/rp250-preset.rp250p");

fn rp250() -> (Model, rp_edit_model::Device) {
    let model = Model::load_builtin().expect("model loads");
    let device = model.find_device(0x5E, 2).expect("RP250").clone();
    (model, device)
}

#[test]
fn parses_a_c_style_preset() {
    let preset = read_preset_xml(FIXTURE).expect("fixture parses");
    assert_eq!(preset.name, "Test Preset");
    assert_eq!(
        preset.params,
        vec![
            PresetParam {
                id: 2497,
                position: 8,
                value: 50
            },
            PresetParam {
                id: 265,
                position: 8,
                value: 1
            },
            PresetParam {
                id: 2626,
                position: 18,
                value: 80
            },
        ]
    );
    assert!(preset.genetxs.is_empty());
}

#[test]
fn writes_then_parses_the_same_preset() {
    let (model, device) = rp250();
    let preset = read_preset_xml(FIXTURE).expect("fixture parses");
    let xml = write_preset_xml(&preset, &device, &model.index).expect("write");
    let reparsed = read_preset_xml(&xml).expect("reparsed");
    assert_eq!(reparsed, preset);

    assert!(xml.contains("<RP250Preset SchemaVersion=\"1.2\""));
    assert!(xml.contains("xmlns=\"http://www.digitech.com/xml/preset\""));
    assert!(xml.contains("<Name>Test Preset</Name>"));
    assert!(xml.contains("<Name>Amp A Gain</Name>"));
    assert!(xml.contains("<Text>On</Text>"));
}

#[test]
fn duplicate_consecutive_parameters_are_written_once() {
    let (model, device) = rp250();
    let preset = Preset {
        name: "Dupes".into(),
        params: vec![
            PresetParam {
                id: 2497,
                position: 8,
                value: 50,
            },
            PresetParam {
                id: 2497,
                position: 8,
                value: 60,
            },
        ],
        genetxs: vec![],
    };
    let xml = write_preset_xml(&preset, &device, &model.index).expect("write");
    assert_eq!(xml.matches("<ID>2497</ID>").count(), 1);
}

#[test]
fn unknown_parameters_are_written_without_name_or_text() {
    let (model, device) = rp250();
    let preset = Preset {
        name: "Unknown".into(),
        params: vec![PresetParam {
            id: 1,
            position: 99,
            value: 7,
        }],
        genetxs: vec![],
    };
    let xml = write_preset_xml(&preset, &device, &model.index).expect("write");
    assert!(xml.contains("<ID>1</ID>"));
    assert!(!xml.contains("<Text>"));
}

#[test]
fn parses_genetx_sections_for_gnx_files() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<GNX3kPreset SchemaVersion="1.2" xmlns="http://www.digitech.com/xml/preset">
  <Name>GNX</Name>
  <Params>
    <Param><ID>768</ID><Position>0</Position><Value>0</Value></Param>
  </Params>
  <Genetx>
    <GenetxModel>
      <Version>Version2</Version>
      <Type>Amp</Type>
      <Channel>1</Channel>
      <Name>Clean</Name>
      <Data>00 01 02</Data>
    </GenetxModel>
  </Genetx>
</GNX3kPreset>"#;
    let preset = read_preset_xml(xml).expect("gnx fixture parses");
    assert_eq!(preset.name, "GNX");
    assert_eq!(preset.params.len(), 1);
    assert_eq!(preset.genetxs.len(), 1);
    let genetx = &preset.genetxs[0];
    assert_eq!(genetx.version, "Version2");
    assert_eq!(genetx.kind, "Amp");
    assert_eq!(genetx.channel, "1");
    assert_eq!(genetx.name, "Clean");
    assert_eq!(genetx.data, "00 01 02");
}

#[test]
fn rejects_malformed_presets() {
    assert!(read_preset_xml("<RP250Preset><Params>").is_err());
    assert!(read_preset_xml(
        "<RP250Preset><Params><Param><ID>x</ID></Param></Params></RP250Preset>"
    )
    .is_err());
}
