//! RP150 signal-path and picker profile.

use super::{ChorusFxRule, Profile};
use rp_edit_proto::ids;

pub(super) const PROFILE: Profile = Profile {
    product_id: ids::RP150,
    picker_rank: 0,
    chorus_fx: ChorusFxRule::FollowPosition,
};
