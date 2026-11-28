//! RP250 signal-path and picker profile.
//!
//! The RP250's Chorus/FX block is fixed before the amp.

use super::{ChorusFxRule, Profile};
use rp_edit_proto::ids;

pub(super) const PROFILE: Profile = Profile {
    product_id: ids::RP250,
    picker_rank: 2,
    chorus_fx: ChorusFxRule::FixedPre,
};
