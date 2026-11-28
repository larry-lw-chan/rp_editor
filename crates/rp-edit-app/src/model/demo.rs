//! Demo preset values and bank names for offline preview.

use rp_edit_model::{Device, Display, Model, ParamKey};
use std::collections::HashMap;

use super::state::BankPresets;

/// Fills every known parameter with its midpoint and picks a valid effect type.
pub(crate) fn demo_values(model: &Model, device: &Device) -> HashMap<ParamKey, u32> {
    let mut values: HashMap<ParamKey, u32> = model
        .index
        .iter()
        .filter_map(|meta| {
            meta.values.as_ref().map(|spec| {
                let midpoint = ((spec.min + spec.max) / 2.0).round() as u32;
                (meta.key, midpoint)
            })
        })
        .collect();

    // Select the first effect type that has parameters for *this* device, so
    // the demo preset shows real knob sets instead of a type from another
    // layout that this device's group cannot resolve.
    for page in device.pages.iter() {
        for list in page.lists.iter() {
            for slot in list.slots.iter() {
                let (Some(type_id), Some(position)) = (slot.type_id, slot.position) else {
                    continue;
                };
                let Some(kind) = slot
                    .types
                    .iter()
                    .find(|kind| kind.settings.is_some())
                    .or_else(|| slot.types.first())
                else {
                    continue;
                };
                let packed = model
                    .index
                    .get(type_id, position)
                    .and_then(|meta| meta.values.as_ref())
                    .is_some_and(|values| values.display == Display::PackedPosId);
                values.insert(
                    ParamKey {
                        position,
                        id: type_id,
                    },
                    if packed { 0 } else { kind.type_id as u32 },
                );
            }
        }
    }
    values
}

/// Creates placeholder user-bank names for offline preview.
pub(crate) fn demo_banks(device: &Device) -> Vec<BankPresets> {
    device
        .banks
        .iter()
        .map(|bank| BankPresets {
            bank: bank.bank,
            name: bank.name.clone(),
            presets: (1..=10)
                .map(|index| format!("User Patch {index:02}"))
                .collect(),
        })
        .collect()
}
