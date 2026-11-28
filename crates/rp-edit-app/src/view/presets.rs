//! Preset browser side panel.

use crate::app::RpeditApp;
use eframe::egui::{self, RichText};

use super::theme;

impl RpeditApp {
    /// Draws the left preset browser and requests the clicked slot.
    pub(crate) fn show_preset_panel(&mut self, ui: &mut egui::Ui) {
        let mut selection = None;
        egui::Panel::left("presets")
            .resizable(true)
            .default_size(230.0)
            .frame(theme::bar(theme::PANEL))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("PRESETS")
                        .color(theme::ACCENT)
                        .strong()
                        .size(14.0),
                );
                ui.add_space(2.0);
                if !self.preset_name.is_empty() {
                    ui.label(
                        RichText::new(&self.preset_name)
                            .color(theme::TEXT)
                            .italics()
                            .size(13.0),
                    );
                }
                ui.add_space(4.0);
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for bank in self.banks.iter() {
                        egui::CollapsingHeader::new(
                            RichText::new(format!("{}  ({})", bank.name, bank.presets.len()))
                                .color(theme::MUTED)
                                .strong()
                                .size(12.0),
                        )
                        .default_open(bank.bank == self.user_bank())
                        .show(ui, |ui| {
                            for (index, name) in bank.presets.iter().enumerate() {
                                let selected = self.selected_preset == Some((bank.bank, index));
                                if ui
                                    .selectable_label(
                                        selected,
                                        RichText::new(format!("{}. {}", index + 1, name))
                                            .size(13.0),
                                    )
                                    .clicked()
                                {
                                    selection = Some((bank.bank, index as u8));
                                }
                            }
                        });
                    }
                });
            });
        if let Some((bank, index)) = selection {
            self.switch_to(bank, index);
        }
    }
}
