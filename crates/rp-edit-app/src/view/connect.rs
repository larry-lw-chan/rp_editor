//! Device layout picker and connection screen.

use crate::app::RpeditApp;
use eframe::egui::{self, RichText};

use super::theme;

impl RpeditApp {
    /// Draws the pre-connection screen and handles scan/connect/offline actions.
    pub(crate) fn show_connect_ui(&mut self, ui: &mut egui::Ui) {
        let mut preview = self.preview_device;
        let mut chosen_port = None;
        let mut scan_requested = false;
        let mut connect_requested = false;
        let mut offline_requested = false;

        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(28.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("DIGITECH")
                        .color(theme::ACCENT)
                        .strong()
                        .size(30.0),
                );
                ui.label(
                    RichText::new("EDITOR")
                        .color(theme::TEXT)
                        .strong()
                        .size(20.0),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Choose a processor layout, or connect a pedal over MIDI.")
                        .color(theme::MUTED),
                );
            });
            ui.add_space(16.0);

            theme::bar(theme::PANEL).show(ui, |ui| {
                ui.set_max_width(640.0);
                ui.label(
                    RichText::new("DEVICE LAYOUT")
                        .color(theme::ACCENT)
                        .strong()
                        .size(12.0),
                );
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("preview_layout")
                        .selected_text(
                            self.available_devices
                                .get(preview)
                                .map(|device| device.name.clone())
                                .unwrap_or_default(),
                        )
                        .show_ui(ui, |ui| {
                            for (index, device) in self.available_devices.iter().enumerate() {
                                if ui
                                    .selectable_label(index == preview, &device.name)
                                    .clicked()
                                {
                                    preview = index;
                                }
                            }
                        });
                    if ui.button("Preview without a device").clicked() {
                        offline_requested = true;
                    }
                });
                ui.add_space(6.0);
                ui.separator();

                ui.label(
                    RichText::new("MIDI CONNECTION")
                        .color(theme::ACCENT)
                        .strong()
                        .size(12.0),
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Port:").color(theme::MUTED));
                    ui.text_edit_singleline(&mut self.port);
                    if ui.button("Scan ports").clicked() {
                        scan_requested = true;
                    }
                    if ui.button("Connect").clicked() {
                        connect_requested = true;
                    }
                });
                if self.ports.is_empty() {
                    ui.label(
                        RichText::new("Leave the port empty to auto-detect a DigiTech interface.")
                            .color(theme::MUTED)
                            .small(),
                    );
                } else {
                    for port in self.ports.clone() {
                        if ui.selectable_label(self.port == port, &port).clicked() {
                            chosen_port = Some(port);
                        }
                    }
                }
            });

            if let Some(error) = self.error.clone() {
                ui.add_space(10.0);
                theme::bar(theme::CARD).show(ui, |ui| {
                    ui.label(RichText::new(error).color(theme::ERROR));
                });
            }
            if !self.status.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new(&self.status).color(theme::MUTED).small());
            }
        });

        if let Some(port) = chosen_port {
            self.port = port;
        }
        self.preview_device = preview;
        if scan_requested {
            match rp_edit_midi::list_ports() {
                Ok(ports) if ports.is_empty() => {
                    self.ports.clear();
                    self.status = "No MIDI ports found".to_string();
                }
                Ok(ports) => {
                    self.status = format!("{} MIDI port(s) found", ports.len());
                    self.ports = ports;
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        if offline_requested {
            self.seed_offline(Some(preview));
        }
        if connect_requested {
            self.connect();
        }
    }
}
