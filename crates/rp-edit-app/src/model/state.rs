//! Preset-browser and dialog state owned by the app.

#[derive(Clone)]
pub(crate) struct BankPresets {
    pub(crate) bank: u8,
    pub(crate) name: String,
    pub(crate) presets: Vec<String>,
}

pub(crate) struct StoreDialog {
    pub(crate) slot: usize,
    pub(crate) name: String,
}
