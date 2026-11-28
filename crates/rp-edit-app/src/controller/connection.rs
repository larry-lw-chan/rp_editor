//! Connection lifecycle and device synchronisation.

use crate::app::{RpeditApp, GLOBAL_POSITION, GUI_MODE};
use crate::model::devices::default_preview_product;
use crate::model::{
    assignment_options, demo_banks, demo_values, layout_rank, offline_assignment_options,
    BankPresets,
};
use rp_edit_midi::{DeviceService, Event};
use rp_edit_model::{Device, Model, ParamKey};
use rp_edit_proto::Notification;
use std::collections::HashMap;

impl RpeditApp {
    /// Loads the built-in model, orders the RP layouts and initialises the app.
    pub(crate) fn new(port: Option<String>, offline: bool) -> Self {
        let model = Model::load_builtin().unwrap_or_else(|error| {
            panic!("built-in device data failed to load: {error}");
        });
        let mut available_devices: Vec<Device> = model.rp_devices().cloned().collect();
        available_devices.sort_by_key(layout_rank);
        let preview_device = available_devices
            .iter()
            .position(|device| device.product_id == default_preview_product())
            .unwrap_or(0);
        let mut app = Self {
            model,
            offline,
            port: port.unwrap_or_default(),
            available_devices,
            connected_name: None,
            ports: Vec::new(),
            preview_device,
            device: None,
            service: None,
            values: HashMap::new(),
            assignments: Vec::new(),
            banks: Vec::new(),
            preset_name: String::new(),
            selected_page: 0,
            selected_block: None,
            selected_preset: None,
            store_dialog: None,
            about: false,
            error: None,
            status: String::new(),
        };
        if offline {
            app.seed_offline(None);
        } else {
            app.connect();
        }
        app
    }

    /// Show the full editor without MIDI, using the selected RP layout.
    pub(crate) fn seed_offline(&mut self, index: Option<usize>) {
        let device = index
            .and_then(|index| self.available_devices.get(index).cloned())
            .or_else(|| {
                self.available_devices
                    .iter()
                    .find(|device| device.product_id == default_preview_product())
                    .cloned()
            })
            .or_else(|| self.available_devices.first().cloned());
        let Some(device) = device else {
            self.error = Some("No device layout is available".to_string());
            return;
        };

        self.offline = true;
        self.connected_name = None;
        self.preset_name = "Demo Preset".to_string();
        self.values = demo_values(&self.model, &device);
        self.assignments = offline_assignment_options(&self.model);
        self.banks = demo_banks(&device);
        self.device = Some(device.clone());
        self.selected_page = 0;
        self.selected_block = None;
        self.selected_preset = None;
        self.error = None;
        self.status = format!("Offline preview — {} (edits stay local)", device.name);
    }

    /// Switch the layout shown in the editor (also used as a compatibility
    /// override when the connected model is not recognised).
    pub(crate) fn select_layout(&mut self, index: usize) {
        let Some(device) = self.available_devices.get(index).cloned() else {
            return;
        };
        self.device = Some(device.clone());
        self.selected_page = 0;
        self.selected_block = None;
        if self.offline {
            self.preset_name = "Demo Preset".to_string();
            self.values = demo_values(&self.model, &device);
            self.assignments = offline_assignment_options(&self.model);
            self.banks = demo_banks(&device);
            self.selected_preset = None;
            self.status = format!("Offline preview — {}", device.name);
        } else {
            let connected = self.connected_name.clone().unwrap_or_default();
            self.status = if connected == device.name {
                format!("Connected to {connected}")
            } else {
                format!("Layout override: {} (connected: {connected})", device.name)
            };
        }
    }

    /// Opens MIDI, matches the pedal to a device layout and loads its state.
    pub(crate) fn connect(&mut self) {
        self.error = None;
        let filter = self.port.trim().to_string();
        let filter = if filter.is_empty() {
            None
        } else {
            Some(filter.as_str())
        };

        match DeviceService::open(filter) {
            Ok(service) => {
                let identity = service.identity().clone();
                let matched = self
                    .model
                    .find_device(identity.family_id, identity.product_id)
                    .cloned();
                let device = matched
                    .clone()
                    .or_else(|| self.available_devices.first().cloned());
                let Some(device) = device else {
                    self.error = Some("No device layout is available".to_string());
                    return;
                };
                if matched.is_none() {
                    self.error = Some(format!(
                        "Unsupported device (family {} product {}); using the {} layout in compatibility mode",
                        identity.family_id, identity.product_id, device.name
                    ));
                }
                let device_name = device.name.clone();
                self.offline = false;
                self.connected_name = Some(device_name.clone());
                self.device = Some(device);
                self.selected_block = None;
                self.service = Some(service);
                if let Some(service) = self.service.as_ref() {
                    let _ = service.set_parameter(GUI_MODE, GLOBAL_POSITION, 1);
                }
                self.status = format!("Connected to {device_name}");
                self.after_connect();
            }
            Err(error) => {
                self.service = None;
                self.device = None;
                self.connected_name = None;
                self.error = Some(format!("Could not connect: {error}"));
            }
        }
    }

    /// Downloads the edit buffer, globals, preset names and assignable parameters.
    fn after_connect(&mut self) {
        let Some(service) = self.service.as_ref() else {
            return;
        };
        let preset_result = service.download_preset();
        let globals_result = service.read_globals();
        let banks = self
            .device
            .as_ref()
            .map(|device| device.banks.clone())
            .unwrap_or_default();
        let mut bank_names = Vec::new();
        for bank in banks.iter() {
            bank_names.push((bank.clone(), service.preset_names(bank.bank)));
        }
        let linkables = service.read_modifier_linkable_list().unwrap_or_default();

        let mut values = HashMap::new();
        let mut preset_name = String::new();
        match preset_result {
            Ok(preset) => {
                preset_name = preset.name;
                for param in preset.params {
                    values.insert(
                        ParamKey {
                            position: param.position,
                            id: param.id,
                        },
                        param.value,
                    );
                }
            }
            Err(error) => self.error = Some(format!("Reading the edit buffer failed: {error}")),
        }
        match globals_result {
            Ok(params) => {
                for param in params {
                    values.insert(
                        ParamKey {
                            position: param.position,
                            id: param.id,
                        },
                        param.value,
                    );
                }
            }
            Err(error) => {
                if self.error.is_none() {
                    self.error = Some(format!("Reading global settings failed: {error}"));
                }
            }
        }
        for (bank, result) in bank_names {
            match result {
                Ok(names) => self.banks.push(BankPresets {
                    bank: bank.bank,
                    name: bank.name,
                    presets: names,
                }),
                Err(error) => {
                    if self.error.is_none() {
                        self.error = Some(format!("Reading preset names failed: {error}"));
                    }
                }
            }
        }
        self.values = values;
        self.preset_name = preset_name;
        self.assignments = assignment_options(&self.model, &linkables);
    }

    /// Reloads the edit buffer after the pedal reports a preset change.
    fn refresh_from_device(&mut self) {
        let result = self
            .service
            .as_ref()
            .map(|service| service.download_preset());
        match result {
            Some(Ok(preset)) => {
                self.preset_name = preset.name;
                self.values = preset
                    .params
                    .iter()
                    .map(|param| {
                        (
                            ParamKey {
                                position: param.position,
                                id: param.id,
                            },
                            param.value,
                        )
                    })
                    .collect();
                self.status = format!("Loaded preset {}", self.preset_name);
            }
            Some(Err(error)) => self.error = Some(error.to_string()),
            None => {}
        }
    }

    /// Drains queued MIDI events and refreshes when the preset moved.
    pub(crate) fn poll_events(&mut self) {
        let mut events = Vec::new();
        if let Some(service) = self.service.as_ref() {
            while let Ok(event) = service.events().try_recv() {
                events.push(event);
            }
        }
        let mut refresh = false;
        for event in events {
            match event {
                Event::Parameter(param) => {
                    self.values.insert(
                        ParamKey {
                            position: param.position,
                            id: param.id,
                        },
                        param.value,
                    );
                }
                Event::Notification(Notification::PresetMoved { .. }) => refresh = true,
                Event::Notification(Notification::ModifierGroupChanged { group_id }) => {
                    self.status = format!("Modifier group {group_id} changed");
                }
                Event::Notification(Notification::Other { .. }) => {}
                Event::Disconnected => {
                    self.service = None;
                    self.error = Some("The MIDI device disconnected".to_string());
                }
            }
        }
        if refresh && self.service.is_some() {
            self.refresh_from_device();
        }
    }
}
