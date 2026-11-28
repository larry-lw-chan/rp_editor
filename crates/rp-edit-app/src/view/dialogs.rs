//! Store-preset and About dialogs.

use crate::app::RpeditApp;
use eframe::egui::{self, RichText};
use rp_edit_proto::message::BANK_USER;

use super::theme;

impl RpeditApp {
    /// Draws the store-preset window and forwards Store/Cancel actions.
    pub(crate) fn show_store_dialog(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let Some(mut dialog) = self.store_dialog.take() else {
            return;
        };
        let names = self
            .banks
            .iter()
            .find(|bank| bank.bank == BANK_USER)
            .map(|bank| bank.presets.clone())
            .unwrap_or_default();

        let mut open = true;
        let mut store = false;
        let mut cancel = false;
        egui::Window::new("Store preset")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(&ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Slot:");
                    egui::ComboBox::from_id_salt("store_slot")
                        .selected_text(
                            names
                                .get(dialog.slot)
                                .map(|name| format!("{}. {name}", dialog.slot + 1))
                                .unwrap_or_default(),
                        )
                        .show_ui(ui, |ui| {
                            for (index, name) in names.iter().enumerate() {
                                if ui
                                    .selectable_label(
                                        index == dialog.slot,
                                        format!("{}. {name}", index + 1),
                                    )
                                    .clicked()
                                {
                                    dialog.slot = index;
                                }
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label("Name:");
                    ui.text_edit_singleline(&mut dialog.name);
                });
                ui.horizontal(|ui| {
                    store = ui.button("Store").clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });

        if store {
            self.store(dialog.slot, dialog.name.clone());
        } else if open && !cancel {
            self.store_dialog = Some(dialog);
        }
    }

    /// Draws the About window when it is open.
    pub(crate) fn show_about(&mut self, ui: &mut egui::Ui) {
        if !self.about {
            return;
        }
        let ctx = ui.ctx().clone();
        let mut open = self.about;
        egui::Window::new("About Digitech_Editor")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(&ctx, |ui| {
                ui.label(
                    RichText::new("Digitech Editor")
                        .color(theme::ACCENT)
                        .strong()
                        .size(22.0),
                );
                ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                ui.label("Cross-platform editor for DigiTech RP guitar processors.");
                ui.label("Protocol and device tables ported from the archived GPLv3 C editor.");
                if let Some(device) = &self.device {
                    ui.separator();
                    ui.label(format!("Current layout: {}", device.name));
                }
                ui.separator();
                ui.label(
                    "Supported in this build: RP150, RP155, RP250, RP255, RP355, RP500, RP1000.",
                );
                ui.label("GNX models need the GeNetX object path and are not enabled yet.");
            });
        self.about = open;
    }
}
