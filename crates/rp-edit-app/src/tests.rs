//! Unit tests for model ordering, demo data and editor rendering helpers.

use crate::model::{
    block_model_label, block_toggle_target, demo_values, hidden_parameters, is_control_stage,
    layout_rank, offline_assignment_options, resolve_selection, signal_order,
};
use crate::view::block_editor::{has_type_choices, type_selector_key};
use crate::view::signal_chain::{chain_tile_width, chain_width, render_chain};
use crate::view::{theme, RenderContext};
use eframe::egui;
use rp_edit_model::{Device, Model, ParamKey};
use rp_edit_proto::ids;
use std::collections::{HashMap, HashSet};

/// Checks that RP1000 exposes ten blocks in its chain.
#[test]
fn rp1000_chain_exposes_ten_effect_blocks() {
    let model = Model::load_builtin().expect("model");
    let device = model.find_device(0x5E, 6).expect("RP1000");
    let page = &device.pages[0];
    assert_eq!(
        page.lists.len(),
        10,
        "RP1000 should list ten effect blocks in the signal chain"
    );
}

/// Verifies the chain panel keeps at least 25% of the window height.
#[test]
fn signal_chain_panel_keeps_a_quarter_of_the_window_height() {
    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::empty());
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1000.0, 800.0),
        )),
        ..Default::default()
    };
    let mut panel_height = 0.0;
    let output = ctx.run_ui(input, |ui| {
        let min_height = ui.ctx().content_rect().height() * 0.25;
        let response = egui::Panel::top("signal_chain")
            .min_size(min_height)
            .show(ui, |ui| {
                ui.allocate_space(egui::vec2(1.0, 1.0));
            });
        panel_height = response.response.rect.height();
    });
    output.drop_without_applying_deltas();

    assert!(
        panel_height >= 200.0,
        "the chain panel should keep at least 25% of an 800 px window (got {panel_height})"
    );
}

/// Ensures Pickup/Misc has one type combo and three distinct fixed parameters.
#[test]
fn pickup_misc_renders_fixed_levels_without_duplicate_type_combos() {
    let model = Model::load_builtin().expect("model");
    let device = model.find_device(0x5E, 2).expect("RP250");
    let list = device.pages[0]
        .lists
        .iter()
        .find(|list| list.label == "Pickup/Misc")
        .expect("RP250 Pickup/Misc block");
    assert_eq!(list.slots.len(), 4);

    let selectors: Vec<_> = list.slots.iter().filter_map(type_selector_key).collect();
    assert_eq!(
        selectors,
        vec![(ids::PICKUP_TYPE as u16, ids::PICKUP_POSITION as u8)],
        "only the pickup slot should render a type combo"
    );

    let keys: Vec<_> = list.slots[1..]
        .iter()
        .map(|slot| {
            assert!(!has_type_choices(slot));
            let settings = slot
                .types
                .first()
                .and_then(|kind| kind.settings.as_ref())
                .expect("fixed settings group");
            assert_eq!(settings.len(), 1);
            (settings[0].position, settings[0].id)
        })
        .collect();
    assert_eq!(
        keys,
        [
            (ids::PRESET_POSITION as u8, ids::PRESET_LEVEL as u16),
            (ids::VOLUME_PRE_FX_POSITION as u8, ids::PRESET_LEVEL as u16),
            (ids::VOLUME_POST_FX_POSITION as u8, ids::PRESET_LEVEL as u16),
        ],
        "the three fixed levels must drive distinct parameters"
    );
}

/// Checks that no block reuses a type-combo ID.
#[test]
fn blocks_do_not_repeat_type_combo_ids() {
    let model = Model::load_builtin().expect("model");
    for device in model.rp_devices() {
        for page in device.pages.iter() {
            for list in page.lists.iter() {
                let mut seen = Vec::new();
                for slot in list.slots.iter() {
                    if let Some(key) = type_selector_key(slot) {
                        assert!(
                            !seen.contains(&key),
                            "{} / {} repeats type combo key {key:?}",
                            device.name,
                            list.label
                        );
                        seen.push(key);
                    }
                }
            }
        }
    }
}

/// Checks that selection falls back to the first block in the chain.
#[test]
fn selection_falls_back_to_the_first_block() {
    let model = Model::load_builtin().expect("model");
    let device = model.find_device(0x5E, 6).expect("RP1000");
    let page = &device.pages[0];
    let values = demo_values(&model, device);
    let order = signal_order(device, page, &values);
    let first = order[0];
    let amplifier = page
        .lists
        .iter()
        .position(|list| list.label == "Amplifier")
        .expect("Amplifier block");

    assert_eq!(
        resolve_selection(&page.lists, &order, Some("Amplifier")),
        Some(amplifier)
    );
    assert_eq!(
        resolve_selection(&page.lists, &order, Some("Missing")),
        Some(first)
    );
    assert_eq!(resolve_selection(&page.lists, &order, None), Some(first));
    assert_eq!(resolve_selection(&page.lists, &[], None), None);
}

/// Maps a device's signal order to block labels for assertions.
fn order_labels<'a>(device: &'a Device, values: &HashMap<ParamKey, u32>) -> Vec<&'a str> {
    let page = &device.pages[0];
    signal_order(device, page, values)
        .into_iter()
        .map(|index| page.lists[index].label.as_str())
        .collect()
}

/// Checks that RP1000 Chorus/FX crosses the amp for Pre/Post.
#[test]
fn rp1000_chorus_fx_moves_across_the_amp_for_pre_and_post() {
    let model = Model::load_builtin().expect("model");
    let device = model.find_device(0x5E, 6).expect("RP1000");
    let values = demo_values(&model, device);
    let position = ParamKey {
        position: ids::CHORUSFX_POSITION as u8,
        id: ids::CHORUSFX_PRE_POST as u16,
    };

    let mut post = values.clone();
    post.insert(position, ids::CHORUSFX_POST as u32);
    assert_eq!(
        order_labels(device, &post),
        [
            "Wah",
            "Compressor",
            "Distortion",
            "Amplifier",
            "Equalizer",
            "Noisegate",
            "Chorus/FX",
            "Delay",
            "Reverb",
            "Expression Pedal",
        ],
        "Post Amp places Chorus/FX after the noise gate"
    );

    let mut pre = values.clone();
    pre.insert(position, ids::CHORUSFX_PRE as u32);
    assert_eq!(
        order_labels(device, &pre),
        [
            "Wah",
            "Compressor",
            "Chorus/FX",
            "Distortion",
            "Amplifier",
            "Equalizer",
            "Noisegate",
            "Delay",
            "Reverb",
            "Expression Pedal",
        ],
        "Pre Amp places Chorus/FX before the distortion and amplifier"
    );
}

/// Checks that RP250 keeps Chorus/FX before the amp.
#[test]
fn rp250_chorus_fx_is_fixed_before_the_amp() {
    let model = Model::load_builtin().expect("model");
    let device = model.find_device(0x5E, 2).expect("RP250");
    let values = demo_values(&model, device);
    assert_eq!(
        order_labels(device, &values),
        [
            "Pickup/Misc",
            "Wah",
            "Compressor",
            "Chorus/FX",
            "Distortion",
            "Amplifier",
            "Equalizer",
            "Noisegate",
            "Delay",
            "Reverb",
            "Expression Pedal",
        ]
    );
}

/// Checks that RP150/RP500 keep Chorus/FX after the amp.
#[test]
fn rp150_and_rp500_use_fixed_post_amp_chorus() {
    let model = Model::load_builtin().expect("model");
    let rp150 = model.find_device(0x5E, 1).expect("RP150");
    let values = demo_values(&model, rp150);
    assert_eq!(
        order_labels(rp150, &values),
        [
            "Pickup",
            "Wah",
            "Compressor",
            "Distortion",
            "Amplifier",
            "Equalizer",
            "Noisegate",
            "Chorus/FX",
            "Delay",
            "Reverb",
        ]
    );

    let rp500 = model.find_device(0x5E, 5).expect("RP500");
    let values = demo_values(&model, rp500);
    assert_eq!(
        order_labels(rp500, &values),
        [
            "Wah",
            "Compressor",
            "Distortion",
            "Amplifier",
            "Equalizer",
            "Noisegate",
            "Chorus/FX",
            "Delay",
            "Reverb",
            "Expression Pedal",
        ]
    );
}

/// Checks that RP355 controller blocks sort after the audio path.
#[test]
fn rp355_controllers_follow_the_audio_path() {
    let model = Model::load_builtin().expect("model");
    let device = model.find_device(0x5E, 9).expect("RP355");
    let page = &device.pages[0];
    let mut values = demo_values(&model, device);
    values.insert(
        ParamKey {
            position: ids::CHORUSFX_POSITION as u8,
            id: ids::CHORUSFX_PRE_POST as u16,
        },
        ids::CHORUSFX_POST as u32,
    );
    assert_eq!(
        order_labels(device, &values),
        [
            "Pickup/Misc",
            "Wah",
            "Compressor",
            "Distortion",
            "Select Amp",
            "Amplifier A",
            "Equalizer A",
            "Amplifier B",
            "Equalizer B",
            "Noisegate",
            "Chorus/FX",
            "Delay",
            "Reverb",
            "Pedal1 Assign",
            "LFO1",
            "LFO2",
            "Global Settings",
            "Tone Library",
        ]
    );

    let chorus = page
        .lists
        .iter()
        .find(|list| list.label == "Chorus/FX")
        .expect("Chorus/FX");
    let lfo = page
        .lists
        .iter()
        .find(|list| list.label == "LFO1")
        .expect("LFO1");
    assert!(!is_control_stage(device, chorus, &values));
    assert!(is_control_stage(device, lfo, &values));
}

/// Checks that the chain LED targets a block's on/off parameter.
#[test]
fn chain_led_targets_the_block_on_off_parameter() {
    let model = Model::load_builtin().expect("model");
    let device = model.find_device(0x5E, 6).expect("RP1000");
    let values = demo_values(&model, device);
    let list = device.pages[0]
        .lists
        .iter()
        .find(|list| list.label == "Wah")
        .expect("RP1000 Wah block");
    let (key, enabled) = block_toggle_target(list, &values).expect("Wah enable switch");
    assert_eq!(key.id, ids::WAH_ON_OFF as u16);
    assert_eq!(key.position, ids::WAH_POSITION as u8);
    assert!(enabled, "the demo preset enables the Wah block");
}

/// Checks that a tile resolves the selected effect-model label.
#[test]
fn chain_tile_shows_the_selected_effect_model() {
    let model = Model::load_builtin().expect("model");
    let device = model.find_device(0x5E, 6).expect("RP1000");
    let values = demo_values(&model, device);
    let list = device.pages[0]
        .lists
        .iter()
        .find(|list| list.label == "Amplifier")
        .expect("RP1000 Amplifier block");
    let label = block_model_label(list, &values).expect("selected amp model");
    assert!(!label.is_empty());
}

/// Checks the demo preset resolves a valid type for every RP1000 slot.
#[test]
fn rp1000_demo_preset_covers_every_block() {
    let model = Model::load_builtin().expect("model");
    let device = model.find_device(0x5E, 6).expect("RP1000");
    let values = demo_values(&model, device);
    for page in device.pages.iter() {
        for list in page.lists.iter() {
            assert!(!list.slots.is_empty(), "{} has no controls", list.label);
            for slot in list.slots.iter() {
                let (Some(type_id), Some(position)) = (slot.type_id, slot.position) else {
                    continue;
                };
                let selected = values
                    .get(&ParamKey {
                        position,
                        id: type_id,
                    })
                    .copied()
                    .unwrap_or(0);
                let kind = slot
                    .types
                    .iter()
                    .find(|kind| kind.type_id == selected as i64);
                assert!(
                    kind.is_some(),
                    "{} selected type {selected} is missing from its group",
                    list.label
                );
                if slot.types.iter().any(|kind| kind.settings.is_some()) {
                    assert!(
                        kind.unwrap().settings.is_some(),
                        "{} selected type has no parameter list",
                        list.label
                    );
                }
            }
        }
    }
}

/// Checks offline assignment options start with None and include modifiers.
#[test]
fn offline_assignment_options_include_none_and_modifiers() {
    let model = Model::load_builtin().expect("model");
    let options = offline_assignment_options(&model);
    assert!(options.len() > 1, "expected assignable parameters");
    assert_eq!(options[0].label, "None");
    assert_eq!(options[0].value, 0);
}

/// Checks the demo expression assignment starts at None.
#[test]
fn demo_values_start_the_expression_assignment_at_none() {
    let model = Model::load_builtin().expect("model");
    let device = model.find_device(0x5E, 6).expect("RP1000");
    let values = demo_values(&model, device);
    let slot = device
        .pages
        .iter()
        .flat_map(|page| page.lists.iter())
        .flat_map(|list| list.slots.iter())
        .find(|slot| slot.type_id == Some(ids::EXP_TYPE as u16))
        .expect("RP1000 expression pedal slot");
    let position = slot.position.expect("position");
    assert_eq!(
        values
            .get(&ParamKey {
                position,
                id: ids::EXP_TYPE as u16,
            })
            .copied(),
        Some(0)
    );
}

/// Checks the picker order puts RP1000 last.
#[test]
fn rp_devices_are_ordered_with_rp1000_last() {
    let model = Model::load_builtin().expect("model");
    let mut devices: Vec<Device> = model.rp_devices().cloned().collect();
    devices.sort_by_key(layout_rank);
    let names: Vec<&str> = devices.iter().map(|device| device.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "DigiTech RP150",
            "DigiTech RP155",
            "DigiTech RP250",
            "DigiTech RP255",
            "DigiTech RP355",
            "DigiTech RP500",
            "DigiTech RP1000",
        ]
    );
}

/// Checks that every supported chain fits the default 1180 px window (minus
/// the preset browser) without a horizontal scrollbar.
#[test]
fn every_chain_fits_the_default_window_width() {
    let model = Model::load_builtin().expect("model");
    let devices: Vec<Device> = model.rp_devices().cloned().collect();
    for device in devices {
        let page = device.pages[0].clone();
        let values = demo_values(&model, &device);
        let assignments = offline_assignment_options(&model);
        let order = signal_order(&device, &page, &values);
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1180.0, 900.0),
            )),
            ..Default::default()
        };
        let mut content_width = 0.0;
        let mut viewport_width = 0.0;
        let output = ctx.run_ui(input, |ui| {
            egui::Panel::top("toolbar").show(ui, |ui| {
                ui.label("toolbar");
            });
            egui::Panel::left("presets")
                .resizable(true)
                .default_size(230.0)
                .frame(theme::bar(theme::PANEL))
                .show(ui, |ui| {
                    ui.label("PRESETS");
                    ui.label("Demo Preset");
                    ui.separator();
                });
            egui::Panel::top("signal_chain")
                .frame(theme::bar(theme::PANEL))
                .show(ui, |ui| {
                    let chain_width = ui.available_width();
                    let scroll = egui::ScrollArea::horizontal()
                        .id_salt("signal_chain_scroll")
                        .auto_shrink([true, false])
                        .show(ui, |ui| {
                            let mut changes = Vec::new();
                            let mut render = RenderContext {
                                index: &model.index,
                                values: &values,
                                assignments: &assignments,
                                changes: &mut changes,
                            };
                            render_chain(
                                ui,
                                &device,
                                &page,
                                &order,
                                None,
                                chain_width,
                                &mut render,
                            );
                        });
                    content_width = scroll.content_size.x;
                    viewport_width = scroll.inner_rect.width();
                });
        });
        output.drop_without_applying_deltas();

        assert!(
            content_width <= viewport_width + 0.5,
            "{} chain needs {content_width} px but the default window gives {viewport_width} px",
            device.name
        );
    }
}

/// Checks that longer chains get narrower tiles and that the request is spread
/// across the chain without exceeding the window.
#[test]
fn tile_width_shrinks_for_longer_chains() {
    let rp250_audio = 10;
    let rp250_controls = 1;
    let rp355_audio = 13;
    let rp355_controls = 5;

    let short = chain_tile_width(932.0, rp250_audio, rp250_controls);
    let long = chain_tile_width(932.0, rp355_audio, rp355_controls);
    assert!(
        long < short,
        "the 18-block RP355 chain needs narrower tiles"
    );

    assert!(
        chain_width(short, rp250_audio, rp250_controls) <= 932.0,
        "the RP250 chain must fit the default window"
    );
    assert!(
        chain_width(long, rp355_audio, rp355_controls) <= 932.0,
        "the RP355 chain must fit the default window"
    );
}

/// Checks that the amplifier block exposes protocol-only controls such as the
/// Presence knob without duplicating the parameters the model already renders.
#[test]
fn hidden_parameters_include_amp_presence() {
    let model = Model::load_builtin().expect("model");
    let devices = [
        (0x5E, 2, "RP250"),
        (0x5E, 5, "RP500"),
        (0x5E, 6, "RP1000"),
        (0x5E, 9, "RP355"),
    ];
    for (family, product, name) in devices {
        let device = model.find_device(family, product).expect(name);
        for list in device.pages[0]
            .lists
            .iter()
            .filter(|list| list.label.starts_with("Amplifier"))
        {
            let hidden = hidden_parameters(&model.index, list);
            let params: Vec<_> = hidden
                .iter()
                .flat_map(|group| group.params.iter())
                .collect();
            assert!(
                params.iter().any(|def| def.id == ids::AMP_PRESENCE as u16),
                "{name} {} should expose the hidden Presence parameter",
                list.label
            );
            let mut rendered = vec![ids::AMP_GAIN, ids::AMP_LEVEL];
            if product == 5 || product == 6 {
                // RP500/RP1000 amp models include the three-band tone stack.
                rendered.extend([ids::AMP_BASS, ids::AMP_MID, ids::AMP_TREBLE]);
            }
            for id in rendered {
                assert!(
                    !params.iter().any(|def| def.id == id as u16),
                    "{name} {} hides the already-rendered parameter {id}",
                    list.label
                );
            }
            // The amp bypass slot shares position 0 with the global parameters;
            // those must not leak into the advanced list.
            assert!(
                !params
                    .iter()
                    .any(|def| def.id == ids::USB_AUDIO_LEVEL as u16),
                "{name} {} pulls in global parameters at position 0",
                list.label
            );
        }
    }
}

/// Checks the Equalizer block picks up Presence when its settings omit it.
#[test]
fn hidden_parameters_include_eq_presence() {
    let model = Model::load_builtin().expect("model");
    let device = model.find_device(0x5E, 5).expect("RP500");
    let list = device.pages[0]
        .lists
        .iter()
        .find(|list| list.label == "Equalizer")
        .expect("RP500 Equalizer");
    let hidden = hidden_parameters(&model.index, list);
    let params: Vec<_> = hidden
        .iter()
        .flat_map(|group| group.params.iter())
        .collect();
    assert!(
        params.iter().any(|def| def.id == ids::EQ_PRESENCE as u16),
        "the RP500 Equalizer should expose Presence as a hidden parameter"
    );
}

/// Checks parameters that the model already covers do not appear twice, and
/// blocks whose settings cover the whole position have no hidden section.
#[test]
fn hidden_parameters_are_unique_and_can_be_empty() {
    let model = Model::load_builtin().expect("model");
    let mut total = 0;
    for device in model.rp_devices() {
        for page in device.pages.iter() {
            for list in page.lists.iter() {
                let groups = hidden_parameters(&model.index, list);
                let mut seen = HashSet::new();
                for group in &groups {
                    for def in &group.params {
                        total += 1;
                        assert!(
                            seen.insert((def.position, def.id)),
                            "{} / {} repeats hidden parameter {} at position {}",
                            device.name,
                            list.label,
                            def.id,
                            def.position
                        );
                        assert!(
                            def.values.max >= def.values.min,
                            "{} / {} has an invalid range for hidden parameter {}",
                            device.name,
                            list.label,
                            def.id
                        );
                    }
                }
            }
        }
    }
    assert!(total > 0, "expected hidden parameters in the RP data");

    let rp355 = model.find_device(0x5E, 9).expect("RP355");
    let lfo = rp355.pages[0]
        .lists
        .iter()
        .find(|list| list.label == "LFO1")
        .expect("RP355 LFO1");
    assert!(
        hidden_parameters(&model.index, lfo).is_empty(),
        "LFO1 renders every parameter at its position"
    );
}
