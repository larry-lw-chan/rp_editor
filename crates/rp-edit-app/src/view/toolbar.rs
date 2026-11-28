//! Main toolbar and menus.

use crate::app::RpeditApp;
use eframe::egui::{self, Layout, RichText};

use super::theme;

impl RpeditApp {
    /// Draws the product brand, menus, device picker and status line.
    pub(crate) fn show_menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("toolbar")
            .frame(theme::bar(theme::PANEL))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("DIGITECH")
                            .color(theme::ACCENT)
                            .strong()
                            .size(20.0),
                    );
                    ui.label(
                        RichText::new("EDITOR")
                            .color(theme::TEXT)
                            .strong()
                            .size(20.0),
                    );
                    ui.add_space(10.0);
                    ui.menu_button("File", |ui| {
                        if ui.button("Quit").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                    ui.menu_button("Preset", |ui| {
                        if ui.button("Store to device…").clicked() {
                            self.open_store_dialog();
                        }
                        if ui.button("Load from file…").clicked() {
                            self.load_from_file();
                        }
                        if ui.button("Save to file…").clicked() {
                            self.save_to_file();
                        }
                    });
                    ui.menu_button("Help", |ui| {
                        if ui.button("About Digitech_Editor").clicked() {
                            self.about = true;
                        }
                    });

                    ui.separator();
                    ui.label(RichText::new("Device").color(theme::MUTED).small());
                    let current = self
                        .device
                        .as_ref()
                        .map(|device| device.name.clone())
                        .unwrap_or_else(|| "None".to_string());
                    let mut chosen = None;
                    egui::ComboBox::from_id_salt("layout_select")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            for (index, device) in self.available_devices.iter().enumerate() {
                                let selected = self
                                    .device
                                    .as_ref()
                                    .is_some_and(|current| current.name == device.name);
                                if ui.selectable_label(selected, &device.name).clicked() {
                                    chosen = Some(index);
                                }
                            }
                        });
                    if let Some(index) = chosen {
                        self.select_layout(index);
                    }

                    if !self.preset_name.is_empty() {
                        ui.separator();
                        ui.label(
                            RichText::new(&self.preset_name)
                                .color(theme::TEXT)
                                .italics()
                                .size(13.0),
                        );
                    }
                    ui.separator();
                    if self.offline {
                        ui.label(
                            RichText::new("OFFLINE")
                                .color(theme::ACCENT)
                                .strong()
                                .size(11.0),
                        );
                    } else if let Some(name) = &self.connected_name {
                        ui.label(RichText::new("LIVE").color(theme::OK).strong().size(11.0));
                        ui.label(RichText::new(name).color(theme::OK).size(11.0));
                    }

                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(&self.status).color(theme::MUTED).small());
                    });
                });
            });
    }
}
