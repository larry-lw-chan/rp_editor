//! Docked block editor and parameter widgets.

use crate::model::{hidden_parameters, AssignmentOption, HiddenParameterGroup};
use eframe::egui::{self, Layout, RichText};
use rp_edit_model::{Display, EffectList, EffectSlot, ParamIndex, ParamKey, ParameterDef};
use rp_edit_proto::ids;
use std::collections::HashMap;

use super::widgets::{knob, note};
use super::{theme, RenderContext};

/// Docked editor for the selected chain block.
pub(crate) fn render_block_editor(ui: &mut egui::Ui, list: &EffectList, ctx: &mut RenderContext) {
    let hidden = hidden_parameters(ctx.index, list);
    let hidden_count: usize = hidden.iter().map(|group| group.params.len()).sum();
    egui::Frame::new()
        .fill(theme::HEADER)
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            let width = ui.available_width();
            ui.set_min_width(width);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&list.label)
                        .color(theme::ACCENT)
                        .strong()
                        .size(18.0),
                );
                if let Some(model) = crate::model::block_model_label(list, ctx.values) {
                    ui.label(RichText::new(model).color(theme::TEXT).size(13.0));
                }
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    let sections = if hidden_count > 0 {
                        format!("{} section(s) · {hidden_count} hidden", list.slots.len())
                    } else {
                        format!("{} section(s)", list.slots.len())
                    };
                    ui.label(RichText::new(sections).color(theme::MUTED).size(10.0));
                });
            });
        });
    ui.add_space(4.0);
    ui.separator();

    let index = ctx.index;
    let values = ctx.values;
    let assignments = ctx.assignments;
    let changes = &mut *ctx.changes;
    egui::ScrollArea::vertical()
        .id_salt("block_editor_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (slot_index, slot) in list.slots.iter().enumerate() {
                if slot_index > 0 {
                    ui.add_space(6.0);
                    ui.separator();
                }
                render_slot(ui, slot_index, index, values, assignments, slot, changes);
            }
            render_hidden_parameters(ui, index, values, &hidden, changes);
        });
}

/// Collapsed advanced section for parameters at this block's positions that the
/// selected effect model does not render.
fn render_hidden_parameters(
    ui: &mut egui::Ui,
    index: &ParamIndex,
    values: &HashMap<ParamKey, u32>,
    groups: &[HiddenParameterGroup],
    changes: &mut Vec<(ParamKey, u32)>,
) {
    let count: usize = groups.iter().map(|group| group.params.len()).sum();
    if count == 0 {
        return;
    }
    ui.add_space(8.0);
    ui.separator();
    egui::CollapsingHeader::new(
        RichText::new(format!("Hidden parameters ({count})"))
            .color(theme::ACCENT)
            .size(12.0),
    )
    .id_salt("block_hidden_parameters")
    .default_open(false)
    .show(ui, |ui| {
        note(
            ui,
            "Additional parameters at this block's signal position that the selected effect model does not show. Some belong to other effect models here, and the device may ignore unsupported values.",
        );
        for group in groups {
            if groups.len() > 1 {
                ui.label(
                    RichText::new(group.position_label.as_deref().unwrap_or("Parameters"))
                        .color(theme::MUTED)
                        .size(11.0),
                );
            }
            render_parameters(ui, index, values, &group.params, changes);
            ui.add_space(4.0);
        }
    });
}

/// A type combo is only meaningful when the group's entries have labels.
/// Single unlabelled groups (for example the fixed Pickup/Misc levels) render
/// their settings directly, matching the archived GTK UI.
pub(crate) fn has_type_choices(slot: &EffectSlot) -> bool {
    slot.types.iter().any(|kind| kind.label.is_some())
}

/// Key for a rendered type combo. Used by tests to ensure blocks do not reuse
/// a combo ID.
pub(crate) fn type_selector_key(slot: &EffectSlot) -> Option<(u16, u8)> {
    let type_id = slot.type_id?;
    let position = slot.position?;
    has_type_choices(slot).then_some((type_id, position))
}

/// Draws enable/type/parameter controls for one section of a block.
fn render_slot(
    ui: &mut egui::Ui,
    slot_index: usize,
    index: &ParamIndex,
    values: &HashMap<ParamKey, u32>,
    assignments: &[AssignmentOption],
    slot: &EffectSlot,
    changes: &mut Vec<(ParamKey, u32)>,
) {
    if let Some(label) = &slot.label {
        ui.label(RichText::new(label).color(theme::MUTED).size(11.0));
    }
    let position = slot.position.unwrap_or(0);

    if let Some(on_off) = slot.on_off {
        let key = ParamKey {
            position,
            id: on_off,
        };
        let mut enabled = values.get(&key).copied().unwrap_or(0) != 0;
        if ui
            .checkbox(
                &mut enabled,
                RichText::new("Enable").color(theme::MUTED).size(11.0),
            )
            .changed()
        {
            changes.push((key, u32::from(enabled)));
        }
    }

    if let Some(type_id) = slot.type_id {
        let packed = index
            .get(type_id, position)
            .and_then(|meta| meta.values.as_ref())
            .is_some_and(|values| values.display == Display::PackedPosId);
        if packed {
            render_assignment(ui, type_id, position, assignments, index, values, changes);
            return;
        }
    }

    if let Some((type_id, _)) = type_selector_key(slot) {
        let key = ParamKey {
            position,
            id: type_id,
        };
        let current = values.get(&key).copied().unwrap_or(0);
        let current_label = slot
            .types
            .iter()
            .find(|kind| kind.type_id == current as i64)
            .and_then(|kind| kind.label.clone())
            .unwrap_or_else(|| current.to_string());

        egui::ComboBox::from_id_salt(("effect_type", slot_index, key.id, key.position))
            .width(188.0)
            .selected_text(RichText::new(current_label).size(12.0))
            .show_ui(ui, |ui| {
                for kind in slot.types.iter() {
                    let label = kind
                        .label
                        .clone()
                        .unwrap_or_else(|| kind.type_id.to_string());
                    if ui
                        .selectable_label(kind.type_id == current as i64, label)
                        .clicked()
                    {
                        changes.push((key, kind.type_id as u32));
                    }
                }
            });

        let selected = changes
            .iter()
            .rev()
            .find(|(changed, _)| *changed == key)
            .map(|(_, value)| *value)
            .unwrap_or(current);
        match slot
            .types
            .iter()
            .find(|kind| kind.type_id == selected as i64)
        {
            Some(kind) => match &kind.settings {
                Some(settings) if !settings.is_empty() => {
                    render_parameters(ui, index, values, settings, changes);
                }
                _ => note(ui, "No extra parameters"),
            },
            None => {
                ui.label(
                    RichText::new(format!("Type {selected} is not in this layout"))
                        .color(theme::ERROR)
                        .size(11.0),
                );
            }
        }
    } else if let Some(kind) = slot
        .types
        .first()
        .filter(|_| slot.type_id.is_some() || slot.on_off.is_none())
    {
        match &kind.settings {
            Some(settings) if !settings.is_empty() => {
                render_parameters(ui, index, values, settings, changes);
            }
            _ => note(ui, "No extra parameters"),
        }
    } else if slot.on_off.is_none() {
        note(ui, "No controls");
    }
}

/// Expression pedal / LFO assignment: a combo of linkable parameters, plus
/// the pedal range for the expression position.
fn render_assignment(
    ui: &mut egui::Ui,
    type_id: u16,
    position: u8,
    assignments: &[AssignmentOption],
    index: &ParamIndex,
    values: &HashMap<ParamKey, u32>,
    changes: &mut Vec<(ParamKey, u32)>,
) {
    let key = ParamKey {
        position,
        id: type_id,
    };
    let current = values.get(&key).copied().unwrap_or(0);
    let current_label = assignments
        .iter()
        .find(|option| option.value == current)
        .map(|option| option.label.clone())
        .unwrap_or_else(|| {
            if current == 0 {
                "None".to_string()
            } else {
                format!("Assignment {current}")
            }
        });

    egui::ComboBox::from_id_salt(("assignment", key.id, key.position))
        .width(188.0)
        .selected_text(RichText::new(current_label).size(12.0))
        .show_ui(ui, |ui| {
            for option in assignments {
                if ui
                    .selectable_label(option.value == current, &option.label)
                    .clicked()
                {
                    changes.push((key, option.value));
                }
            }
        });

    if assignments.is_empty() {
        note(ui, "Connect the device to read its assignment list");
    }

    if position == ids::EXP_POSITION as u8 {
        render_fixed_parameter(
            ui,
            index,
            values,
            ids::EXP_MIN as u16,
            position,
            "Min",
            changes,
        );
        render_fixed_parameter(
            ui,
            index,
            values,
            ids::EXP_MAX as u16,
            position,
            "Max",
            changes,
        );
    }
}

/// Draws a labelled knob and numeric value for a fixed parameter ID.
fn render_fixed_parameter(
    ui: &mut egui::Ui,
    index: &ParamIndex,
    values: &HashMap<ParamKey, u32>,
    id: u16,
    position: u8,
    label: &str,
    changes: &mut Vec<(ParamKey, u32)>,
) {
    let key = ParamKey { position, id };
    let mut value = values.get(&key).copied().unwrap_or(0);
    let (min, max) = index
        .get(id, position)
        .and_then(|meta| meta.values.as_ref())
        .map(|spec| {
            (
                spec.min.max(0.0).round() as u32,
                spec.max.max(0.0).round() as u32,
            )
        })
        .unwrap_or((0, 99));

    ui.horizontal(|ui| {
        ui.set_min_width(200.0);
        ui.add_sized(
            [92.0, 16.0],
            egui::Label::new(RichText::new(label).color(theme::MUTED).size(11.0)),
        );
        let mut changed = knob(ui, &mut value, min, max);
        if ui
            .add_sized(
                [42.0, 18.0],
                egui::DragValue::new(&mut value).range(min..=max).speed(1.0),
            )
            .changed()
        {
            changed = true;
        }
        let text = index
            .format_value(id, position, value)
            .unwrap_or_else(|| value.to_string());
        ui.label(RichText::new(text).color(theme::TEXT).size(11.0));
        if changed {
            changes.push((key, value));
        }
    });
}

/// Lays out a parameter list in a responsive 1–4 column grid.
fn render_parameters(
    ui: &mut egui::Ui,
    index: &ParamIndex,
    values: &HashMap<ParamKey, u32>,
    settings: &[ParameterDef],
    changes: &mut Vec<(ParamKey, u32)>,
) {
    if settings.is_empty() {
        note(ui, "No extra parameters");
        return;
    }
    let available = ui.available_width().max(260.0);
    let per_row = ((available / 250.0).floor() as usize).clamp(1, 4);
    for chunk in settings.chunks(per_row) {
        ui.horizontal(|ui| {
            for def in chunk {
                render_parameter(ui, index, values, def, changes);
            }
        });
    }
}

/// Draws one parameter's label, knob, numeric field and formatted value.
fn render_parameter(
    ui: &mut egui::Ui,
    index: &ParamIndex,
    values: &HashMap<ParamKey, u32>,
    def: &ParameterDef,
    changes: &mut Vec<(ParamKey, u32)>,
) {
    let key = ParamKey {
        position: def.position,
        id: def.id,
    };
    let mut value = values.get(&key).copied().unwrap_or(0);
    let min = def.values.min.max(0.0).round() as u32;
    let max = def.values.max.max(0.0).round() as u32;

    ui.allocate_ui_with_layout(
        egui::vec2(240.0, 22.0),
        Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add_sized(
                [100.0, 16.0],
                egui::Label::new(RichText::new(&def.label).color(theme::MUTED).size(11.0)),
            );
            let mut changed = knob(ui, &mut value, min, max);
            if ui
                .add_sized(
                    [44.0, 18.0],
                    egui::DragValue::new(&mut value).range(min..=max).speed(1.0),
                )
                .changed()
            {
                changed = true;
            }
            let text = index
                .format_value(def.id, def.position, value)
                .unwrap_or_else(|| value.to_string());
            ui.label(RichText::new(text).color(theme::TEXT).size(11.0));
            if changed {
                changes.push((key, value));
            }
        },
    );
}
