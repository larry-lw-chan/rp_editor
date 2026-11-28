//! Signal-chain order derived from the unit's hardware path.

use rp_edit_model::{Device, EffectList, ParamKey};
use rp_edit_proto::ids;
use std::collections::HashMap;

use super::devices::{self, ChorusFxRule};

/// Stage numbers encode the unit's hardware audio path. Audio blocks run
/// between IN and OUT; blocks at `CONTROL_STAGE` and above are controllers,
/// not audio, and are shown after OUT.
const CONTROL_STAGE: u16 = 200;

/// Original list indices sorted into the unit's signal-path order. The sort is
/// stable, so blocks on the same stage keep their data order.
pub(crate) fn signal_order(
    device: &Device,
    page: &rp_edit_model::Page,
    values: &HashMap<ParamKey, u32>,
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..page.lists.len()).collect();
    order.sort_by_key(|&index| signal_stage(device, &page.lists[index], values));
    order
}

/// Returns true when a block is a controller rather than an audio-path block.
pub(crate) fn is_control_stage(
    device: &Device,
    list: &EffectList,
    values: &HashMap<ParamKey, u32>,
) -> bool {
    signal_stage(device, list, values) >= CONTROL_STAGE
}

/// Hardware signal-path stage for one block. Ties keep the data order.
fn signal_stage(device: &Device, list: &EffectList, values: &HashMap<ParamKey, u32>) -> u16 {
    match list.label.as_str() {
        "Pickup" | "Pickup/Misc" => 0,
        "Wah" => 10,
        "Compressor" => 20,
        "Chorus/FX" => chorusfx_stage(device, list, values),
        "Distortion" => 40,
        "Select Amp" => 50,
        "Amplifier" | "Amplifier A" => 52,
        "Equalizer A" => 54,
        "Amplifier B" => 56,
        "Equalizer B" => 58,
        "Equalizer" => 60,
        "Noisegate" => 70,
        "Delay" => 90,
        "Reverb" => 100,
        "Expression Pedal" | "Pedal1 Assign" | "LFO1" | "LFO2" | "Tone Library"
        | "Global Settings" => CONTROL_STAGE,
        _ => 150,
    }
}

/// Chorus/FX sits between the compressor and distortion when set to Pre Amp,
/// and after the noise gate when set to Post Amp. RP250/RP255 have a fixed
/// pre-amp Chorus/FX; units without the Position parameter are fixed post.
fn chorusfx_stage(device: &Device, list: &EffectList, values: &HashMap<ParamKey, u32>) -> u16 {
    if devices::chorus_fx_rule(device.product_id) == ChorusFxRule::FixedPre {
        return 30;
    }
    let has_position = list
        .slots
        .iter()
        .any(|slot| slot.type_id == Some(ids::CHORUSFX_PRE_POST as u16));
    if has_position {
        let key = ParamKey {
            position: ids::CHORUSFX_POSITION as u8,
            id: ids::CHORUSFX_PRE_POST as u16,
        };
        let current = values
            .get(&key)
            .copied()
            .unwrap_or(ids::CHORUSFX_POST as u32);
        if current == ids::CHORUSFX_PRE as u32 {
            return 30;
        }
    }
    80
}

/// Original list index of the selected block in signal-path order, falling
/// back to the first block.
pub(crate) fn resolve_selection(
    lists: &[EffectList],
    order: &[usize],
    selected: Option<&str>,
) -> Option<usize> {
    let first = *order.first()?;
    Some(
        selected
            .and_then(|selected| {
                order
                    .iter()
                    .copied()
                    .find(|&index| lists[index].label == selected)
            })
            .unwrap_or(first),
    )
}

/// First on/off parameter of a block, as `(key, enabled)`. Used by the chain
/// tile's bypass LED; blocks without an enable switch return `None`.
pub(crate) fn block_toggle_target(
    list: &EffectList,
    values: &HashMap<ParamKey, u32>,
) -> Option<(ParamKey, bool)> {
    list.slots.iter().find_map(|slot| {
        let id = slot.on_off?;
        let position = slot.position?;
        let key = ParamKey { position, id };
        Some((key, values.get(&key).copied().unwrap_or(0) != 0))
    })
}

/// Label of the effect model currently selected for a block (for example the
/// amp model of the Amplifier block). Assignment-only groups have no types.
pub(crate) fn block_model_label(
    list: &EffectList,
    values: &HashMap<ParamKey, u32>,
) -> Option<String> {
    list.slots.iter().find_map(|slot| {
        let type_id = slot.type_id?;
        let position = slot.position?;
        let current = values
            .get(&ParamKey {
                position,
                id: type_id,
            })
            .copied()
            .unwrap_or(0);
        slot.types
            .iter()
            .find(|kind| kind.type_id == current as i64)
            .and_then(|kind| kind.label.clone())
            .filter(|label| !label.is_empty())
    })
}
