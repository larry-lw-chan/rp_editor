//! Parameter change application.

use crate::app::RpeditApp;
use rp_edit_model::ParamKey;

impl RpeditApp {
    /// Stores queued edits locally and sends them to the pedal when connected.
    pub(crate) fn apply_changes(&mut self, changes: Vec<(ParamKey, u32)>) {
        for (key, value) in changes {
            if self.values.get(&key).copied() == Some(value) {
                continue;
            }
            self.values.insert(key, value);
            if let Some(service) = self.service.as_ref() {
                if let Err(error) = service.set_parameter(key.id, key.position, value) {
                    self.error = Some(error.to_string());
                    break;
                }
            }
        }
    }
}
