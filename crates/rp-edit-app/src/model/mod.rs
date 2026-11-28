//! Application data model: state, assignments, demo presets and signal order.

pub(crate) mod assignments;
pub(crate) mod demo;
pub(crate) mod devices;
pub(crate) mod hidden;
pub(crate) mod signal;
pub(crate) mod state;

pub(crate) use assignments::{assignment_options, offline_assignment_options, AssignmentOption};
pub(crate) use demo::{demo_banks, demo_values};
pub(crate) use devices::layout_rank;
pub(crate) use hidden::{hidden_parameters, HiddenParameterGroup};
pub(crate) use signal::{
    block_model_label, block_toggle_target, is_control_stage, resolve_selection, signal_order,
};
pub(crate) use state::{BankPresets, StoreDialog};
