//! Preset browser actions and store dialog control.

use crate::app::RpeditApp;
use crate::model::{BankPresets, StoreDialog};
use rp_edit_proto::message::BANK_USER;

impl RpeditApp {
    /// Asks the pedal to load a preset, or previews the slot when offline.
    pub(crate) fn switch_to(&mut self, bank: u8, index: u8) {
        let result = self
            .service
            .as_ref()
            .map(|service| service.switch_preset(bank, index));
        match result {
            Some(Ok(())) => {
                self.selected_preset = Some((bank, index as usize));
                self.status = format!("Loading preset {}", index as usize + 1);
            }
            Some(Err(error)) => self.error = Some(error.to_string()),
            None if self.offline => {
                self.selected_preset = Some((bank, index as usize));
                self.status = format!("Previewing slot {} (offline)", index as usize + 1);
            }
            None => {}
        }
    }

    /// Opens the store-preset dialog pre-filled with the current preset name.
    pub(crate) fn open_store_dialog(&mut self) {
        self.store_dialog = Some(StoreDialog {
            slot: 0,
            name: self.preset_name.clone(),
        });
    }

    /// Stores the edit buffer in a user slot and refreshes preset names.
    pub(crate) fn store(&mut self, slot: usize, name: String) {
        let result = self
            .service
            .as_ref()
            .map(|service| service.store_preset(slot as u8, &name));
        match result {
            Some(Ok(())) => {
                self.status = format!("Stored preset in slot {}", slot + 1);
                self.reload_names();
            }
            Some(Err(error)) => self.error = Some(error.to_string()),
            None => self.error = Some("Store needs a connected device".to_string()),
        }
    }

    /// Returns the bank number of the user-preset bank.
    pub(crate) fn user_bank(&self) -> u8 {
        self.banks
            .iter()
            .find(|bank| bank.bank == BANK_USER)
            .map(|bank| bank.bank)
            .unwrap_or(1)
    }

    /// Re-reads preset names for every bank of the current device.
    fn reload_names(&mut self) {
        let banks = self
            .device
            .as_ref()
            .map(|device| device.banks.clone())
            .unwrap_or_default();
        let Some(service) = self.service.as_ref() else {
            return;
        };
        let mut updated = Vec::new();
        for bank in banks.iter() {
            match service.preset_names(bank.bank) {
                Ok(names) => updated.push(BankPresets {
                    bank: bank.bank,
                    name: bank.name.clone(),
                    presets: names,
                }),
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        if !updated.is_empty() {
            self.banks = updated;
        }
    }
}
