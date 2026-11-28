//! Typed device model, loaded from `data/*.toml` and validated.

use crate::raw::*;
use crate::value::{Display, ValueSpec};
use rp_edit_proto::ids;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("failed to parse {file}: {source}")]
    Toml {
        file: &'static str,
        #[source]
        source: toml::de::Error,
    },
    #[error("unknown identifier {name}")]
    UnknownId { name: String },
    #[error("{what} {value} is out of range")]
    OutOfRange { what: &'static str, value: i64 },
    #[error("unknown {what} reference {name}")]
    UnknownRef { what: &'static str, name: String },
    #[error("value {name} has min {min} > max {max}")]
    InvalidRange { name: String, min: f64, max: f64 },
    #[error("circular extra-value reference at {name}")]
    CircularValue { name: String },
    #[error("empty {what} {name}")]
    Empty { what: &'static str, name: String },
    #[error("preset XML: {0}")]
    Xml(String),
}

/// Key identifying one parameter in the signal chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ParamKey {
    pub position: u8,
    pub id: u16,
}

#[derive(Debug, Clone)]
pub struct ParameterDef {
    pub id: u16,
    pub position: u8,
    pub label: String,
    pub values_name: String,
    pub values: Arc<ValueSpec>,
}

#[derive(Debug, Clone)]
pub struct EffectType {
    pub type_id: i64,
    pub label: Option<String>,
    pub settings: Option<Arc<Vec<ParameterDef>>>,
}

#[derive(Debug, Clone)]
pub struct EffectSlot {
    pub label: Option<String>,
    pub on_off: Option<u16>,
    pub type_id: Option<u16>,
    pub position: Option<u8>,
    pub types: Arc<Vec<EffectType>>,
}

#[derive(Debug, Clone)]
pub struct EffectList {
    pub label: String,
    pub slots: Arc<Vec<EffectSlot>>,
}

#[derive(Debug, Clone)]
pub struct Page {
    pub name: String,
    pub lists: Arc<Vec<EffectList>>,
    pub rows: u32,
}

#[derive(Debug, Clone)]
pub struct Bank {
    pub name: String,
    pub bank: u8,
}

#[derive(Debug, Clone)]
pub struct Device {
    pub name: String,
    pub family_id: u8,
    pub product_id: u8,
    pub pages: Arc<Vec<Page>>,
    pub banks: Arc<Vec<Bank>>,
}

impl Device {
    /// Root element used by X-Edit preset files (see `file_types` in gui.c).
    pub fn preset_root(&self) -> &'static str {
        match self.product_id as i32 {
            ids::RP150 => "RP150Preset",
            ids::RP155 => "RP155Preset",
            ids::RP250 => "RP250Preset",
            ids::RP255 => "RP255Preset",
            ids::RP355 => "RP355Preset",
            ids::RP500 => "RP500Preset",
            ids::RP1000 => "RP1000Preset",
            ids::GNX4 => "GNX4Preset",
            ids::GNX3000 => "GNX3kPreset",
            _ => "Preset",
        }
    }

    /// File extension (without the leading dot) used by the C file filters.
    pub fn preset_extension(&self) -> &'static str {
        match self.product_id as i32 {
            ids::RP150 => "rp150p",
            ids::RP155 => "rp155p",
            ids::RP250 => "rp250p",
            ids::RP255 => "rp255p",
            ids::RP355 => "rp355p",
            ids::RP500 => "rp500p",
            ids::RP1000 => "rp1000p",
            ids::GNX4 => "g4p",
            ids::GNX3000 => "g3kp",
            _ => "preset",
        }
    }

    pub fn is_rp(&self) -> bool {
        self.family_id == 0x5E
    }
}

#[derive(Debug, Clone)]
pub struct Modifier {
    pub label: String,
    pub id: u16,
    pub position: u8,
    pub values: Option<Arc<ValueSpec>>,
}

#[derive(Debug, Clone)]
pub struct XmlSetting {
    pub id: u16,
    pub position: u8,
    pub label: String,
    pub values: Option<Arc<ValueSpec>>,
    pub labels: Vec<(i64, String)>,
}

/// One merged metadata record per `(id, position)`.
///
/// The C implementation keeps this information in three places:
/// `EffectSettings` (range/display), `xml_settings[]` (preset XML names and
/// label groups) and `modifiers[]` (expression pedal / LFO display names).
/// Merging them here removes the duplication while keeping each field's
/// original purpose.
#[derive(Debug, Clone)]
pub struct ParamMeta {
    pub key: ParamKey,
    pub label: String,
    pub values: Option<Arc<ValueSpec>>,
    pub xml_label: Option<String>,
    pub xml_labels: Vec<(i64, String)>,
    pub modifier_label: Option<String>,
}

impl ParamMeta {
    pub fn xml_name(&self) -> &str {
        self.xml_label.as_deref().unwrap_or(&self.label)
    }

    pub fn xml_labels(&self) -> &[(i64, String)] {
        &self.xml_labels
    }
}

#[derive(Debug, Default, Clone)]
pub struct ParamIndex {
    entries: HashMap<ParamKey, ParamMeta>,
    positions: HashMap<i64, String>,
}

impl ParamIndex {
    pub fn get(&self, id: u16, position: u8) -> Option<&ParamMeta> {
        self.entries.get(&ParamKey { position, id })
    }

    pub fn position_name(&self, position: u8) -> Option<&str> {
        self.positions.get(&(position as i64)).map(String::as_str)
    }

    /// `(Name, Text)` for a preset XML parameter, or `None` when unknown
    /// (matching `preset_xml.c`, which omits both elements then).
    pub fn format_xml(&self, id: u16, position: u8, value: u32) -> Option<(String, String)> {
        let meta = self.get(id, position)?;
        let name = meta.xml_name().to_string();
        let text = meta
            .xml_labels()
            .iter()
            .find(|(candidate, _)| *candidate == value as i64)
            .map(|(_, label)| label.clone())
            .or_else(|| meta.values.as_ref().map(|spec| spec.format_xml(value)))
            .unwrap_or_else(|| value.to_string());
        Some((name, text))
    }

    /// Display text for the GUI.
    pub fn format_value(&self, id: u16, position: u8, value: u32) -> Option<String> {
        let meta = self.get(id, position)?;
        if let Some(spec) = &meta.values {
            return Some(spec.format_display(value));
        }
        Some(
            meta.xml_labels()
                .iter()
                .find(|(candidate, _)| *candidate == value as i64)
                .map(|(_, label)| label.clone())
                .unwrap_or_else(|| value.to_string()),
        )
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &ParamMeta> {
        self.entries.values()
    }
}

#[derive(Debug, Clone)]
pub struct Model {
    pub devices: Vec<Device>,
    pub values: BTreeMap<String, Arc<ValueSpec>>,
    pub params: BTreeMap<String, Arc<Vec<ParameterDef>>>,
    pub groups: BTreeMap<String, Arc<Vec<EffectType>>>,
    pub slots: BTreeMap<String, Arc<Vec<EffectSlot>>>,
    pub lists: BTreeMap<String, Arc<Vec<EffectList>>>,
    pub pages: BTreeMap<String, Arc<Vec<Page>>>,
    pub banks: BTreeMap<String, Arc<Vec<Bank>>>,
    pub modifiers: Vec<Modifier>,
    pub xml_settings: Vec<XmlSetting>,
    pub index: ParamIndex,
    /// Non-fatal data-quality notes collected while loading.
    pub warnings: Vec<String>,
}

impl Model {
    /// Load the model embedded at compile time from `data/`.
    pub fn load_builtin() -> Result<Self, ModelError> {
        Self::from_sources(
            crate::DATA_VALUES,
            crate::DATA_PARAMS,
            crate::DATA_EFFECTS,
            crate::DATA_MODIFIERS,
            crate::DATA_XML,
            crate::DATA_POSITIONS,
        )
    }

    pub fn from_sources(
        values_toml: &str,
        params_toml: &str,
        effects_toml: &str,
        modifiers_toml: &str,
        xml_toml: &str,
        positions_toml: &str,
    ) -> Result<Self, ModelError> {
        let raw_values: RawValuesFile = parse("values.toml", values_toml)?;
        let raw_params: RawParamsFile = parse("params.toml", params_toml)?;
        let raw_effects: RawEffectsFile = parse("effects.toml", effects_toml)?;
        let raw_modifiers: RawModifiersFile = parse("modifiers.toml", modifiers_toml)?;
        let raw_xml: RawXmlFile = parse("xml.toml", xml_toml)?;
        let raw_positions: RawPositionsFile = parse("positions.toml", positions_toml)?;

        let mut warnings = Vec::new();
        let values = build_values(&raw_values.values, &mut warnings)?;

        for (name, spec) in &values {
            validate_spec(name, spec, &mut warnings)?;
        }

        let mut params: BTreeMap<String, Arc<Vec<ParameterDef>>> = BTreeMap::new();
        for (name, list) in &raw_params.lists {
            let mut defs = Vec::with_capacity(list.entries.len());
            for entry in &list.entries {
                let id = as_u16(&entry.id, "parameter ID")?;
                let position = as_u8(&entry.position, "parameter position")?;
                let (values_name, values) = match &entry.values {
                    Some(values_name) => {
                        let spec = values.get(values_name).cloned().ok_or_else(|| {
                            ModelError::UnknownRef {
                                what: "value",
                                name: values_name.clone(),
                            }
                        })?;
                        (values_name.clone(), spec)
                    }
                    None => {
                        warnings.push(format!("parameter {} has no value spec", entry.label));
                        (String::new(), Arc::new(ValueSpec::plain_default()))
                    }
                };
                defs.push(ParameterDef {
                    id,
                    position,
                    label: entry.label.clone(),
                    values_name,
                    values,
                });
            }
            params.insert(name.clone(), Arc::new(defs));
        }

        let mut groups: BTreeMap<String, Arc<Vec<EffectType>>> = BTreeMap::new();
        for (name, list) in &raw_effects.groups {
            let mut types = Vec::with_capacity(list.entries.len());
            for entry in &list.entries {
                let settings = match &entry.settings {
                    Some(settings_name) => {
                        let defs = params.get(settings_name).cloned().ok_or_else(|| {
                            ModelError::UnknownRef {
                                what: "parameter list",
                                name: settings_name.clone(),
                            }
                        })?;
                        Some(defs)
                    }
                    None => None,
                };
                types.push(EffectType {
                    type_id: resolve(&entry.type_id)?,
                    label: entry.label.clone(),
                    settings,
                });
            }
            groups.insert(name.clone(), Arc::new(types));
        }

        let mut slots: BTreeMap<String, Arc<Vec<EffectSlot>>> = BTreeMap::new();
        for (name, list) in &raw_effects.slots {
            let mut entries = Vec::with_capacity(list.entries.len());
            for entry in &list.entries {
                // Slots without a type group are on/off only (for example the
                // RP1000 "Amp Loop" and "Amp/Cab Bypass" switches).
                let types =
                    match &entry.group {
                        Some(group_name) => groups.get(group_name).cloned().ok_or_else(|| {
                            ModelError::UnknownRef {
                                what: "effect group",
                                name: group_name.clone(),
                            }
                        })?,
                        None => Arc::new(Vec::new()),
                    };
                entries.push(EffectSlot {
                    label: entry.label.clone(),
                    on_off: optional_u16(&entry.on_off)?,
                    type_id: optional_u16(&entry.type_id)?,
                    position: optional_u8(&entry.position)?,
                    types,
                });
            }
            slots.insert(name.clone(), Arc::new(entries));
        }

        let mut lists: BTreeMap<String, Arc<Vec<EffectList>>> = BTreeMap::new();
        for (name, list) in &raw_effects.lists {
            let mut entries = Vec::with_capacity(list.entries.len());
            for entry in &list.entries {
                let slot_list =
                    slots
                        .get(&entry.slots)
                        .cloned()
                        .ok_or_else(|| ModelError::UnknownRef {
                            what: "effect slot list",
                            name: entry.slots.clone(),
                        })?;
                entries.push(EffectList {
                    label: entry.label.clone(),
                    slots: slot_list,
                });
            }
            lists.insert(name.clone(), Arc::new(entries));
        }

        let mut pages: BTreeMap<String, Arc<Vec<Page>>> = BTreeMap::new();
        for (name, list) in &raw_effects.pages {
            let mut entries = Vec::with_capacity(list.entries.len());
            for entry in &list.entries {
                let effect_lists =
                    lists
                        .get(&entry.lists)
                        .cloned()
                        .ok_or_else(|| ModelError::UnknownRef {
                            what: "effect list",
                            name: entry.lists.clone(),
                        })?;
                entries.push(Page {
                    name: entry.name.clone(),
                    lists: effect_lists,
                    rows: entry.rows.max(1),
                });
            }
            pages.insert(name.clone(), Arc::new(entries));
        }

        let mut banks: BTreeMap<String, Arc<Vec<Bank>>> = BTreeMap::new();
        for (name, list) in &raw_effects.banks {
            let mut entries = Vec::with_capacity(list.entries.len());
            for entry in &list.entries {
                entries.push(Bank {
                    name: entry.name.clone(),
                    bank: as_u8(&entry.bank, "preset bank")?,
                });
            }
            banks.insert(name.clone(), Arc::new(entries));
        }

        let mut devices = Vec::with_capacity(raw_effects.devices.len());
        for (name, raw) in &raw_effects.devices {
            let page_list =
                pages
                    .get(&raw.pages)
                    .cloned()
                    .ok_or_else(|| ModelError::UnknownRef {
                        what: "page list",
                        name: raw.pages.clone(),
                    })?;
            let bank_list =
                banks
                    .get(&raw.banks)
                    .cloned()
                    .ok_or_else(|| ModelError::UnknownRef {
                        what: "bank list",
                        name: raw.banks.clone(),
                    })?;
            if page_list.is_empty() {
                return Err(ModelError::Empty {
                    what: "page list",
                    name: name.clone(),
                });
            }
            devices.push(Device {
                name: raw.name.clone(),
                family_id: as_u8(&raw.family_id, "family ID")?,
                product_id: as_u8(&raw.product_id, "product ID")?,
                pages: page_list,
                banks: bank_list,
            });
        }

        let mut modifiers = Vec::with_capacity(raw_modifiers.modifiers.entries.len());
        for entry in &raw_modifiers.modifiers.entries {
            let values = match &entry.values {
                Some(values_name) => Some(values.get(values_name).cloned().ok_or_else(|| {
                    ModelError::UnknownRef {
                        what: "value",
                        name: values_name.clone(),
                    }
                })?),
                None => None,
            };
            modifiers.push(Modifier {
                label: entry.label.clone(),
                id: as_u16(&entry.id, "modifier ID")?,
                position: as_u8(&entry.position, "modifier position")?,
                values,
            });
        }

        let mut xml_settings = Vec::with_capacity(raw_xml.xml.entries.len());
        for entry in &raw_xml.xml.entries {
            let values = match &entry.values {
                Some(values_name) => Some(values.get(values_name).cloned().ok_or_else(|| {
                    ModelError::UnknownRef {
                        what: "value",
                        name: values_name.clone(),
                    }
                })?),
                None => None,
            };
            let mut labels = Vec::with_capacity(entry.labels.len());
            for label in &entry.labels {
                labels.push((resolve(&label.type_id)?, label.label.clone()));
            }
            xml_settings.push(XmlSetting {
                id: as_u16(&entry.id, "XML parameter ID")?,
                position: as_u8(&entry.position, "XML parameter position")?,
                label: entry.label.clone(),
                values,
                labels,
            });
        }

        let positions = build_positions(&raw_positions.positions)?;
        let index = build_index(
            &params,
            &modifiers,
            &xml_settings,
            &positions,
            &mut warnings,
        );

        Ok(Self {
            devices,
            values,
            params,
            groups,
            slots,
            lists,
            pages,
            banks,
            modifiers,
            xml_settings,
            index,
            warnings,
        })
    }

    pub fn find_device(&self, family_id: u8, product_id: u8) -> Option<&Device> {
        self.devices
            .iter()
            .find(|device| device.family_id == family_id && device.product_id == product_id)
    }

    pub fn device_by_name(&self, name: &str) -> Option<&Device> {
        self.devices.iter().find(|device| device.name == name)
    }

    /// Devices implemented in v1: the RP family. GNX models need the GeNetX
    /// object path and are intentionally not advertised yet.
    pub fn rp_devices(&self) -> impl Iterator<Item = &Device> {
        self.devices.iter().filter(|device| device.is_rp())
    }
}

fn parse<T: serde::de::DeserializeOwned>(file: &'static str, text: &str) -> Result<T, ModelError> {
    toml::from_str(text).map_err(|source| ModelError::Toml { file, source })
}

fn resolve(value: &Sym) -> Result<i64, ModelError> {
    match value {
        Sym::Name(name) => ids::lookup(name)
            .map(i64::from)
            .ok_or_else(|| ModelError::UnknownId { name: name.clone() }),
        Sym::Number(number) => Ok(*number),
    }
}

fn as_u16(value: &Sym, what: &'static str) -> Result<u16, ModelError> {
    let resolved = resolve(value)?;
    u16::try_from(resolved).map_err(|_| ModelError::OutOfRange {
        what,
        value: resolved,
    })
}

fn as_u8(value: &Sym, what: &'static str) -> Result<u8, ModelError> {
    let resolved = resolve(value)?;
    u8::try_from(resolved).map_err(|_| ModelError::OutOfRange {
        what,
        value: resolved,
    })
}

fn optional_u16(value: &Option<Sym>) -> Result<Option<u16>, ModelError> {
    let Some(value) = value else { return Ok(None) };
    let resolved = resolve(value)?;
    if resolved < 0 {
        return Ok(None);
    }
    Ok(Some(u16::try_from(resolved).map_err(|_| {
        ModelError::OutOfRange {
            what: "parameter ID",
            value: resolved,
        }
    })?))
}

fn optional_u8(value: &Option<Sym>) -> Result<Option<u8>, ModelError> {
    let Some(value) = value else { return Ok(None) };
    let resolved = resolve(value)?;
    if resolved < 0 {
        return Ok(None);
    }
    Ok(Some(u8::try_from(resolved).map_err(|_| {
        ModelError::OutOfRange {
            what: "position",
            value: resolved,
        }
    })?))
}

fn build_values(
    raws: &BTreeMap<String, RawValueSpec>,
    _warnings: &mut Vec<String>,
) -> Result<BTreeMap<String, Arc<ValueSpec>>, ModelError> {
    let mut cache = HashMap::new();
    for name in raws.keys() {
        build_value(name, raws, &mut cache, &mut Vec::new())?;
    }
    Ok(cache.into_iter().collect())
}

fn build_value(
    name: &str,
    raws: &BTreeMap<String, RawValueSpec>,
    cache: &mut HashMap<String, Arc<ValueSpec>>,
    stack: &mut Vec<String>,
) -> Result<Arc<ValueSpec>, ModelError> {
    if let Some(spec) = cache.get(name) {
        return Ok(spec.clone());
    }
    if stack.iter().any(|item| item == name) {
        return Err(ModelError::CircularValue { name: name.into() });
    }
    let raw = raws
        .get(name)
        .ok_or_else(|| ModelError::UnknownRef {
            what: "value",
            name: name.into(),
        })?
        .clone();
    if raw.min > raw.max {
        return Err(ModelError::InvalidRange {
            name: name.into(),
            min: raw.min,
            max: raw.max,
        });
    }
    stack.push(name.to_string());
    let mut spec = ValueSpec::from_raw(&raw);
    if let Some(extra) = &raw.extra {
        spec.extra = Some(build_value(extra, raws, cache, stack)?);
    }
    stack.pop();
    let spec = Arc::new(spec);
    cache.insert(name.to_string(), spec.clone());
    Ok(spec)
}

fn validate_spec(
    name: &str,
    spec: &ValueSpec,
    warnings: &mut Vec<String>,
) -> Result<(), ModelError> {
    if spec.min > spec.max {
        return Err(ModelError::InvalidRange {
            name: name.into(),
            min: spec.min,
            max: spec.max,
        });
    }
    if spec.display == Display::Label {
        let covered = spec.labels.len() as f64;
        let needed = spec.max - spec.min + 1.0;
        if spec.labels.is_empty() {
            warnings.push(format!(
                "value {name} uses labels but has no label list (XML labels may cover it)"
            ));
        } else if covered < needed {
            warnings.push(format!(
                "value {name} has {} labels for {} values",
                spec.labels.len(),
                needed
            ));
        }
    }
    if let Some(extra) = &spec.extra {
        validate_spec(&format!("{name} (extra)"), extra, warnings)?;
    }
    Ok(())
}

fn build_positions(raw: &BTreeMap<String, String>) -> Result<HashMap<i64, String>, ModelError> {
    let mut positions = HashMap::new();
    for (key, label) in raw {
        let value = if let Ok(number) = key.parse::<i64>() {
            number
        } else {
            ids::lookup(key)
                .map(i64::from)
                .ok_or_else(|| ModelError::UnknownId { name: key.clone() })?
        };
        positions.insert(value, label.clone());
    }
    Ok(positions)
}

fn build_index(
    params: &BTreeMap<String, Arc<Vec<ParameterDef>>>,
    modifiers: &[Modifier],
    xml_settings: &[XmlSetting],
    positions: &HashMap<i64, String>,
    warnings: &mut Vec<String>,
) -> ParamIndex {
    let mut index = ParamIndex {
        entries: HashMap::new(),
        positions: positions.clone(),
    };
    for defs in params.values() {
        for def in defs.iter() {
            let key = ParamKey {
                position: def.position,
                id: def.id,
            };
            match index.entries.entry(key) {
                Entry::Vacant(slot) => {
                    slot.insert(ParamMeta {
                        key,
                        label: def.label.clone(),
                        values: Some(def.values.clone()),
                        xml_label: None,
                        xml_labels: Vec::new(),
                        modifier_label: None,
                    });
                }
                Entry::Occupied(mut existing) => {
                    let meta = existing.get_mut();
                    if meta.label != def.label {
                        warnings.push(format!(
                            "parameter id {} position {}: labels differ ({} / {}); using the first",
                            def.id, def.position, meta.label, def.label
                        ));
                    }
                }
            }
        }
    }

    for setting in xml_settings {
        let key = ParamKey {
            position: setting.position,
            id: setting.id,
        };
        let meta = index.entries.entry(key).or_insert_with(|| ParamMeta {
            key,
            label: setting.label.clone(),
            values: setting.values.clone(),
            xml_label: None,
            xml_labels: Vec::new(),
            modifier_label: None,
        });
        meta.xml_label = Some(setting.label.clone());
        meta.xml_labels = setting.labels.clone();
        if meta.values.is_none() {
            meta.values = setting.values.clone();
        }
    }

    for modifier in modifiers {
        if modifier.label == "None" {
            continue;
        }
        let key = ParamKey {
            position: modifier.position,
            id: modifier.id,
        };
        let meta = index.entries.entry(key).or_insert_with(|| ParamMeta {
            key,
            label: modifier.label.clone(),
            values: modifier.values.clone(),
            xml_label: None,
            xml_labels: Vec::new(),
            modifier_label: None,
        });
        meta.modifier_label = Some(modifier.label.clone());
        if meta.values.is_none() {
            meta.values = modifier.values.clone();
        }
    }

    index
}
