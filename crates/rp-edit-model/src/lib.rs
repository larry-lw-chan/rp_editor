//! Device, effect and parameter model for DigiTech RP processors.
//!
//! The tables in the archived C implementation (`reference/effects.c`) are extracted
//! into human-readable TOML under `data/` by
//! `tools/extract_legacy_tables.py` and loaded here. Parameter IDs are symbolic
//! names resolved through `rp_edit_proto::ids`, which is generated from the
//! archived C headers.

pub mod model;
pub mod preset;
pub mod raw;
pub mod value;

pub use model::{
    Bank, Device, EffectList, EffectSlot, EffectType, Model, ModelError, Page, ParamIndex,
    ParamKey, ParamMeta, ParameterDef,
};
pub use preset::{read_preset_xml, write_preset_xml, Genetx, Preset, PresetParam};
pub use value::{Display, ValueSpec};

pub const DATA_VALUES: &str = include_str!("../../../data/values.toml");
pub const DATA_PARAMS: &str = include_str!("../../../data/params.toml");
pub const DATA_EFFECTS: &str = include_str!("../../../data/effects.toml");
pub const DATA_MODIFIERS: &str = include_str!("../../../data/modifiers.toml");
pub const DATA_XML: &str = include_str!("../../../data/xml.toml");
pub const DATA_POSITIONS: &str = include_str!("../../../data/positions.toml");
