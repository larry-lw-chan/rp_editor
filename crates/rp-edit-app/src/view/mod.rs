//! egui views and shared rendering context.

pub(crate) mod block_editor;
pub(crate) mod connect;
pub(crate) mod dialogs;
pub(crate) mod editor;
pub(crate) mod presets;
pub(crate) mod signal_chain;
pub(crate) mod theme;
pub(crate) mod toolbar;
pub(crate) mod widgets;

use crate::model::AssignmentOption;
use rp_edit_model::{ParamIndex, ParamKey};
use std::collections::HashMap;

/// State borrowed by the chain and block-editor renderers for one frame.
pub(crate) struct RenderContext<'a> {
    pub(crate) index: &'a ParamIndex,
    pub(crate) values: &'a HashMap<ParamKey, u32>,
    pub(crate) assignments: &'a [AssignmentOption],
    pub(crate) changes: &'a mut Vec<(ParamKey, u32)>,
}
