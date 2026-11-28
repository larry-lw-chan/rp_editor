//! Application state and the eframe entry point.

use crate::model::{AssignmentOption, BankPresets, StoreDialog};
use crate::view::theme;
use eframe::egui::{self, RichText};
use rp_edit_midi::DeviceService;
use rp_edit_model::{Device, Model, ParamKey};
use rp_edit_proto::ids;
use std::collections::HashMap;

pub(crate) const GUI_MODE: u16 = ids::GUI_MODE_ON_OFF as u16;
pub(crate) const GLOBAL_POSITION: u8 = ids::GLOBAL_POSITION as u8;

pub(crate) struct RpeditApp {
    pub(crate) model: Model,
    pub(crate) offline: bool,
    pub(crate) port: String,
    pub(crate) available_devices: Vec<Device>,
    pub(crate) connected_name: Option<String>,
    pub(crate) ports: Vec<String>,
    pub(crate) preview_device: usize,
    pub(crate) device: Option<Device>,
    pub(crate) service: Option<DeviceService>,
    pub(crate) values: HashMap<ParamKey, u32>,
    /// Assignable parameters for the expression pedal / LFOs.
    pub(crate) assignments: Vec<AssignmentOption>,
    pub(crate) banks: Vec<BankPresets>,
    pub(crate) preset_name: String,
    pub(crate) selected_page: usize,
    /// Label of the block selected in the signal chain (session-only).
    pub(crate) selected_block: Option<String>,
    pub(crate) selected_preset: Option<(u8, usize)>,
    pub(crate) store_dialog: Option<StoreDialog>,
    pub(crate) about: bool,
    pub(crate) error: Option<String>,
    pub(crate) status: String,
}

impl eframe::App for RpeditApp {
    /// Draws the connect screen or the editor, plus the banner and dialogs.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_events();

        if !self.offline && (self.service.is_none() || self.device.is_none()) {
            self.show_connect_ui(ui);
            self.show_about(ui);
            return;
        }

        self.show_menu(ui);

        if self.error.is_some() || !self.status.is_empty() {
            egui::Panel::top("banner")
                .frame(theme::bar(theme::CARD))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if let Some(error) = self.error.clone() {
                            ui.label(RichText::new("!").color(theme::ERROR).strong());
                            ui.label(RichText::new(error).color(theme::ERROR));
                            if ui.small_button("Dismiss").clicked() {
                                self.error = None;
                            }
                        } else {
                            ui.label(RichText::new(&self.status).color(theme::MUTED).small());
                        }
                    });
                });
        }

        self.show_preset_panel(ui);
        self.show_editor(ui);
        self.show_store_dialog(ui);
        self.show_about(ui);
    }
}

impl Drop for RpeditApp {
    /// Sends GUI-mode off to the pedal when the application exits.
    fn drop(&mut self) {
        if let Some(service) = self.service.as_ref() {
            let _ = service.set_parameter(GUI_MODE, GLOBAL_POSITION, 0);
        }
    }
}
