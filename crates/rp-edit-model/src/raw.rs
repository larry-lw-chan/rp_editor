//! Raw TOML shapes. These mirror `data/*.toml` one-to-one and are converted
//! into the typed model by [`crate::model`].

use serde::Deserialize;
use std::collections::BTreeMap;

/// A symbolic identifier or a literal number, as written in the data files.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Sym {
    Name(String),
    Number(i64),
}

impl Sym {
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Name(name) => Some(name),
            Self::Number(_) => None,
        }
    }
}

fn default_display() -> String {
    "plain".to_string()
}

fn default_step() -> f64 {
    1.0
}

fn default_rows() -> u32 {
    1
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawValueSpec {
    pub min: f64,
    pub max: f64,
    #[serde(default = "default_display")]
    pub display: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub offset: f64,
    #[serde(default = "default_step")]
    pub step: f64,
    #[serde(default)]
    pub decimal: Option<u8>,
    #[serde(default)]
    pub suffix: Option<String>,
    #[serde(default)]
    pub extra: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RawValuesFile {
    pub values: BTreeMap<String, RawValueSpec>,
}

#[derive(Debug, Deserialize)]
pub struct RawList<T> {
    pub entries: Vec<T>,
}

#[derive(Debug, Deserialize)]
pub struct RawParam {
    pub label: String,
    pub id: Sym,
    pub position: Sym,
    #[serde(default)]
    pub values: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RawParamsFile {
    #[serde(flatten)]
    pub lists: BTreeMap<String, RawList<RawParam>>,
}

#[derive(Debug, Deserialize)]
pub struct RawGroup {
    #[serde(rename = "type")]
    pub type_id: Sym,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub settings: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RawSlot {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub on_off: Option<Sym>,
    #[serde(rename = "type", default)]
    pub type_id: Option<Sym>,
    #[serde(default)]
    pub position: Option<Sym>,
    #[serde(default)]
    pub group: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RawEffectList {
    pub label: String,
    pub slots: String,
}

#[derive(Debug, Deserialize)]
pub struct RawPage {
    pub name: String,
    pub lists: String,
    #[serde(default = "default_rows")]
    pub rows: u32,
}

#[derive(Debug, Deserialize)]
pub struct RawBank {
    pub name: String,
    pub bank: Sym,
}

#[derive(Debug, Deserialize)]
pub struct RawDevice {
    pub name: String,
    pub family_id: Sym,
    pub product_id: Sym,
    pub pages: String,
    pub banks: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawEffectsFile {
    #[serde(default)]
    pub groups: BTreeMap<String, RawList<RawGroup>>,
    #[serde(default)]
    pub slots: BTreeMap<String, RawList<RawSlot>>,
    #[serde(default)]
    pub lists: BTreeMap<String, RawList<RawEffectList>>,
    #[serde(default)]
    pub pages: BTreeMap<String, RawList<RawPage>>,
    #[serde(default)]
    pub banks: BTreeMap<String, RawList<RawBank>>,
    #[serde(default)]
    pub devices: BTreeMap<String, RawDevice>,
}

#[derive(Debug, Deserialize)]
pub struct RawModifier {
    pub label: String,
    pub id: Sym,
    pub position: Sym,
    #[serde(default)]
    pub values: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RawModifiersFile {
    pub modifiers: RawList<RawModifier>,
}

#[derive(Debug, Deserialize)]
pub struct RawXmlLabel {
    #[serde(rename = "type")]
    pub type_id: Sym,
    pub label: String,
}

#[derive(Debug, Deserialize)]
pub struct RawXmlSetting {
    pub id: Sym,
    pub position: Sym,
    pub label: String,
    #[serde(default)]
    pub values: Option<String>,
    #[serde(default)]
    pub labels: Vec<RawXmlLabel>,
}

#[derive(Debug, Deserialize)]
pub struct RawXmlFile {
    pub xml: RawList<RawXmlSetting>,
}

#[derive(Debug, Deserialize)]
pub struct RawPositionsFile {
    pub positions: BTreeMap<String, String>,
}
