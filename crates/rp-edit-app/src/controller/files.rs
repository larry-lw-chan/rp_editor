//! Preset XML import/export controllers.

use crate::app::RpeditApp;
use rp_edit_model::{read_preset_xml, write_preset_xml, ParamKey, Preset, PresetParam};
use rp_edit_proto::Param;

impl RpeditApp {
    /// Prompts for a path and writes the current values as X-Edit XML.
    pub(crate) fn save_to_file(&mut self) {
        let Some(device) = self.device.clone() else {
            self.error = Some("Not connected".to_string());
            return;
        };
        let extension = device.preset_extension();
        let default_name = if self.preset_name.is_empty() {
            "preset".to_string()
        } else {
            self.preset_name.clone()
        };
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Preset", &[extension])
            .set_file_name(format!("{default_name}.{extension}"))
            .save_file()
        else {
            return;
        };

        let mut params: Vec<PresetParam> = self
            .values
            .iter()
            .map(|(key, value)| PresetParam {
                id: key.id,
                position: key.position,
                value: *value,
            })
            .collect();
        params.sort_by_key(|param| (param.position, param.id));
        let preset = Preset {
            name: self.preset_name.clone(),
            params,
            genetxs: Vec::new(),
        };
        let written = write_preset_xml(&preset, &device, &self.model.index).and_then(|xml| {
            std::fs::write(&path, xml)
                .map_err(|error| rp_edit_model::ModelError::Xml(error.to_string()))
        });
        match written {
            Ok(()) => self.status = format!("Saved {}", path.display()),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Prompts for an XML preset, uploads it when connected or applies it offline.
    pub(crate) fn load_from_file(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "DigiTech presets",
                &[
                    "rp150p", "rp155p", "rp250p", "rp255p", "rp355p", "rp500p", "rp1000p", "g4p",
                    "g3kp",
                ],
            )
            .pick_file()
        else {
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                self.error = Some(format!("Reading {} failed: {error}", path.display()));
                return;
            }
        };
        let preset = match read_preset_xml(&text) {
            Ok(preset) => preset,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        let params: Vec<Param> = preset
            .params
            .iter()
            .map(|param| Param {
                id: param.id,
                position: param.position,
                value: param.value,
            })
            .collect();
        let result = self
            .service
            .as_ref()
            .map(|service| service.upload_preset(&preset.name, &params));
        match result {
            Some(Ok(())) => {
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
                self.status = format!("Loaded {}", path.display());
            }
            Some(Err(error)) => self.error = Some(error.to_string()),
            None if self.offline => {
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
                self.status = format!("Loaded {} (offline)", path.display());
            }
            None => self.error = Some("Not connected".to_string()),
        }
    }
}
