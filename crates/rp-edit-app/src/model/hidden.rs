//! Protocol parameters that the selected effect model does not render.
//!
//! The C-derived tables only list the parameters a given model exposes, but the
//! unit's parameter map often has more controls at the same signal position
//! (for example `AMP_PRESENCE` in the amplifier block). This module finds them
//! so the block editor can offer an advanced section without per-device tables.

use rp_edit_model::{Display, EffectList, ParamIndex, ParamKey, ParameterDef, ValueSpec};
use rp_edit_proto::ids;
use std::collections::{HashMap, HashSet};

/// Hidden parameters for one signal-chain position.
pub(crate) struct HiddenParameterGroup {
    pub(crate) position_label: Option<String>,
    pub(crate) params: Vec<ParameterDef>,
}

/// Additional editable parameters at the block's settings-bearing slot positions
/// that no type in the block renders. Entries without a value range, packed
/// assignment selectors, XML label selectors and on/off switches are skipped
/// because they cannot be shown as knobs.
pub(crate) fn hidden_parameters(
    index: &ParamIndex,
    list: &EffectList,
) -> Vec<HiddenParameterGroup> {
    let mut positions: Vec<u8> = Vec::new();
    let mut shown = HashSet::new();

    for slot in list.slots.iter() {
        let Some(position) = slot.position else {
            continue;
        };
        let has_settings = slot.type_id.is_some()
            || slot.types.iter().any(|kind| {
                kind.settings
                    .as_ref()
                    .is_some_and(|settings| !settings.is_empty())
            });
        if has_settings && !positions.contains(&position) {
            positions.push(position);
        }
        if let Some(id) = slot.on_off {
            shown.insert(ParamKey { position, id });
        }
        for kind in slot.types.iter() {
            if let Some(settings) = &kind.settings {
                for def in settings.iter() {
                    shown.insert(ParamKey {
                        position: def.position,
                        id: def.id,
                    });
                }
            }
        }
        if let Some(id) = slot.type_id {
            shown.insert(ParamKey { position, id });
            // The expression pedal assignment renders Min/Max as separate
            // fixed parameters outside the type settings list.
            let packed = index
                .get(id, position)
                .and_then(|meta| meta.values.as_ref())
                .is_some_and(|values| values.display == Display::PackedPosId);
            if packed && position == ids::EXP_POSITION as u8 {
                shown.insert(ParamKey {
                    position,
                    id: ids::EXP_MIN as u16,
                });
                shown.insert(ParamKey {
                    position,
                    id: ids::EXP_MAX as u16,
                });
            }
        }
    }

    let mut groups = Vec::new();
    for position in positions {
        let mut metas: Vec<_> = index
            .iter()
            .filter(|meta| {
                meta.key.position == position
                    && !shown.contains(&meta.key)
                    && meta.xml_labels.is_empty()
                    && meta.values.as_ref().is_some_and(|values| {
                        values.display != Display::PackedPosId && !is_on_off(values)
                    })
            })
            .collect();
        metas.sort_by_key(|meta| meta.key.id);

        // Repeated labels at one position (several effect models can use the
        // same word, for example "Balance") get the parameter ID as a suffix.
        let mut label_counts: HashMap<String, usize> = HashMap::new();
        for meta in &metas {
            *label_counts.entry(meta.label.clone()).or_default() += 1;
        }
        let params: Vec<ParameterDef> = metas
            .into_iter()
            .map(|meta| {
                let mut label = meta.label.clone();
                if label_counts.get(&meta.label).copied().unwrap_or(0) > 1 {
                    label.push_str(&format!(" #{}", meta.key.id));
                }
                ParameterDef {
                    id: meta.key.id,
                    position: meta.key.position,
                    label,
                    values_name: String::new(),
                    values: meta.values.clone().expect("filtered to value specs"),
                }
            })
            .collect();

        if !params.is_empty() {
            groups.push(HiddenParameterGroup {
                position_label: index.position_name(position).map(str::to_owned),
                params,
            });
        }
    }
    groups
}

/// On/off switches are rendered as checkboxes by their section, not as hidden
/// knobs; keep them out of the advanced list.
fn is_on_off(values: &ValueSpec) -> bool {
    values.labels.len() == 2
        && values.labels[0].eq_ignore_ascii_case("off")
        && values.labels[1].eq_ignore_ascii_case("on")
}
