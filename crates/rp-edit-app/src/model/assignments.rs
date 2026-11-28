//! Expression-pedal / LFO assignment options.

use rp_edit_model::Model;
use rp_edit_proto::Linkable;

#[derive(Clone)]
pub(crate) struct AssignmentOption {
    pub(crate) label: String,
    pub(crate) value: u32,
}

/// Builds expression/LFO choices from the pedal's linkable-parameter list.
pub(crate) fn assignment_options(model: &Model, linkables: &[Linkable]) -> Vec<AssignmentOption> {
    let mut options = vec![AssignmentOption {
        label: "None".to_string(),
        value: 0,
    }];
    for linkable in linkables {
        let label = model
            .index
            .get(linkable.id, linkable.position)
            .map(|meta| meta.label.clone())
            .unwrap_or_else(|| format!("Parameter {} @ {}", linkable.id, linkable.position));
        options.push(AssignmentOption {
            label,
            value: ((linkable.position as u32) << 16) | linkable.id as u32,
        });
    }
    options
}

/// Builds assignment choices from the static modifier table used offline.
pub(crate) fn offline_assignment_options(model: &Model) -> Vec<AssignmentOption> {
    let mut options = vec![AssignmentOption {
        label: "None".to_string(),
        value: 0,
    }];
    for modifier in model
        .modifiers
        .iter()
        .filter(|modifier| modifier.label != "None")
    {
        options.push(AssignmentOption {
            label: modifier.label.clone(),
            value: ((modifier.position as u32) << 16) | modifier.id as u32,
        });
    }
    options
}
