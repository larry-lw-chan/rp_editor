//! The extracted data must load, validate and describe all RP devices.

use rp_edit_model::{Display, Model, ParamKey};

fn model() -> Model {
    Model::load_builtin().expect("builtin data loads")
}

#[test]
fn loads_every_device_and_all_rp_pages() {
    let model = model();
    assert_eq!(model.devices.len(), 9, "seven RP plus two GNX devices");

    let rp: Vec<_> = model.rp_devices().collect();
    assert_eq!(rp.len(), 7);
    for device in rp {
        assert!(!device.pages.is_empty(), "{} has no pages", device.name);
        for page in device.pages.iter() {
            assert!(
                !page.lists.is_empty(),
                "{} page has no effects",
                device.name
            );
            for list in page.lists.iter() {
                assert!(!list.slots.is_empty(), "{} list has no slots", list.label);
                for slot in list.slots.iter() {
                    assert!(
                        !slot.types.is_empty() || slot.on_off.is_some(),
                        "{} slot has neither types nor an on/off parameter",
                        list.label
                    );
                    for kind in slot.types.iter() {
                        if let Some(settings) = &kind.settings {
                            assert!(
                                !settings.is_empty(),
                                "{} type has an empty parameter list",
                                list.label
                            );
                        }
                    }
                }
            }
        }
        assert!(
            !device.banks.is_empty(),
            "{} has no preset banks",
            device.name
        );
        assert!(device.preset_root().ends_with("Preset"));
        assert!(!device.preset_extension().is_empty());
    }
}

#[test]
fn identifies_rp250_by_protocol_ids() {
    let model = model();
    let device = model
        .find_device(0x5E, 2)
        .expect("RP250 is defined by family 0x5E product 2");
    assert_eq!(device.name, "DigiTech RP250");
    assert_eq!(device.preset_root(), "RP250Preset");
    assert_eq!(device.preset_extension(), "rp250p");
}

#[test]
fn parameter_metadata_is_merged() {
    let model = model();
    let amp_gain = model
        .index
        .get(2497, 8)
        .expect("AMP_GAIN at AMP_A_POSITION");

    // Settings label, XML label and value spec all live in one record.
    // The GUI label comes from the effect's own parameter list ("Gain"); the
    // XML label is the device-wide one used by preset files ("Amp A Gain").
    assert_eq!(amp_gain.label, "Gain");
    assert_eq!(amp_gain.xml_name(), "Amp A Gain");
    assert_eq!(model.index.format_value(2497, 8, 50).as_deref(), Some("50"));
    assert_eq!(
        model.index.format_xml(2497, 8, 50),
        Some(("Amp A Gain".to_string(), "50".to_string()))
    );

    // Label-valued parameter, name and label mapping from the XML table.
    let amp_enable = model.index.get(265, 8).expect("AMP_ON_OFF at Amp A");
    assert_eq!(
        amp_enable.xml_labels(),
        &[(0, "Off".to_string()), (1, "On".to_string())]
    );
    assert_eq!(
        model.index.format_xml(265, 8, 1),
        Some(("Amp A Enable".to_string(), "On".to_string()))
    );

    // Position names come from Positions[] in effects.c.
    assert_eq!(model.index.position_name(8), Some("Amp A"));
    assert_eq!(model.index.position_name(18), Some("Preset"));
}

#[test]
fn modifier_and_xml_metadata_share_the_index() {
    let model = model();
    let key = ParamKey {
        id: 2497,
        position: 8,
    };
    let modifier = model
        .modifiers
        .iter()
        .find(|modifier| modifier.id == key.id && modifier.position == key.position);
    if let Some(modifier) = modifier {
        assert_eq!(
            model
                .index
                .get(key.id, key.position)
                .unwrap()
                .modifier_label
                .as_deref(),
            Some(modifier.label.as_str())
        );
    }

    // Every XML entry resolves to a name and a value spec (or falls back to a
    // raw number), and every value spec must be internally consistent.
    for setting in &model.xml_settings {
        assert!(!setting.label.is_empty());
        assert!(
            model.index.get(setting.id, setting.position).is_some(),
            "xml setting {} position {} missing from the index",
            setting.id,
            setting.position
        );
    }
    for (name, spec) in &model.values {
        assert!(spec.min <= spec.max, "{name} has an inverted range");
        if spec.display == Display::Label {
            assert!(
                !spec.labels.is_empty() || !spec.extra.is_none(),
                "{name} has no labels at all"
            );
        }
    }
}

#[test]
fn every_parameter_resolves_to_an_id_and_value_spec() {
    let model = model();
    let mut count = 0;
    for defs in model.params.values() {
        for def in defs.iter() {
            count += 1;
            assert!(!def.label.is_empty());
            assert!(model.values.contains_key(&def.values_name) || def.values_name.is_empty());
        }
    }
    assert!(
        count > 300,
        "expected the RP tables to contribute many parameters"
    );
    assert!(model.index.len() > 300);
}

#[test]
fn data_quality_notes_are_actionable() {
    let model = model();
    for warning in &model.warnings {
        assert!(
            !warning.contains("unknown"),
            "unresolved reference in data: {warning}"
        );
    }
}
