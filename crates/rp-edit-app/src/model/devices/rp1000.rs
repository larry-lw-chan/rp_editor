//! RP1000 signal-path and picker profile.
//!
//! Chorus/FX follows its Position parameter (Pre Amp / Post Amp).

use super::{ChorusFxRule, Profile};
use rp_edit_proto::ids;

pub(super) const PROFILE: Profile = Profile {
    product_id: ids::RP1000,
    picker_rank: 6,
    chorus_fx: ChorusFxRule::FollowPosition,
};
