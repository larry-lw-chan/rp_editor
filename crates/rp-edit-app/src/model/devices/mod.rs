//! Per-device signal-path profiles.
//!
//! The heavy device/effect tables live in `rp-edit-model` (`data/*.toml`). This
//! module only holds the small amount of UI behaviour that differs by model:
//! picker order and where Chorus/FX sits relative to the amp.

mod rp1000;
mod rp150;
mod rp155;
mod rp250;
mod rp255;
mod rp355;
mod rp500;

use rp_edit_model::Device;
use rp_edit_proto::ids;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChorusFxRule {
    /// Chorus/FX always runs before the amp (RP250/RP255).
    FixedPre,
    /// Read the effect's Position parameter; default to post when absent.
    FollowPosition,
}

pub(crate) struct Profile {
    pub(crate) product_id: i32,
    pub(crate) picker_rank: usize,
    pub(crate) chorus_fx: ChorusFxRule,
}

const PROFILES: [Profile; 7] = [
    rp150::PROFILE,
    rp155::PROFILE,
    rp250::PROFILE,
    rp255::PROFILE,
    rp355::PROFILE,
    rp500::PROFILE,
    rp1000::PROFILE,
];

/// Finds the profile for a product ID, if the model is known.
fn profile_for(product_id: u8) -> Option<&'static Profile> {
    PROFILES
        .iter()
        .find(|profile| profile.product_id == product_id as i32)
}

/// Returns the device's Chorus/FX placement rule, defaulting to Position-follow.
pub(crate) fn chorus_fx_rule(product_id: u8) -> ChorusFxRule {
    profile_for(product_id)
        .map(|profile| profile.chorus_fx)
        .unwrap_or(ChorusFxRule::FollowPosition)
}

/// Display order for the device picker: ascending model number, RP1000 last.
pub(crate) fn layout_rank(device: &Device) -> usize {
    profile_for(device.product_id)
        .map(|profile| profile.picker_rank)
        .unwrap_or(PROFILES.len())
}

/// Product the offline preview selects when no layout was chosen.
pub(crate) fn default_preview_product() -> u8 {
    ids::RP250 as u8
}
