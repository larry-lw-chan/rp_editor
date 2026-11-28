//! RP355 signal-path and picker profile.
//!
//! Chorus/FX follows its Position parameter (Pre Amp / Post Amp).

use super::{ChorusFxRule, Profile};
use rp_edit_proto::ids;

pub(super) const PROFILE: Profile = Profile {
    product_id: ids::RP355,
    picker_rank: 4,
    chorus_fx: ChorusFxRule::FollowPosition,
};
