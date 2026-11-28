//! RP155 signal-path and picker profile.

use super::{ChorusFxRule, Profile};
use rp_edit_proto::ids;

pub(super) const PROFILE: Profile = Profile {
    product_id: ids::RP155,
    picker_rank: 1,
    chorus_fx: ChorusFxRule::FollowPosition,
};
