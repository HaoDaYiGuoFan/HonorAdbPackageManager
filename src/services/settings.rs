//! Tiny local settings store (`Data/settings.json`). Currently only remembers
//! the last successful wireless ADB address.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SettingsService {
    #[serde(rename = "LastWirelessAddress", default)]
    pub last_wireless_address: String,
}

impl SettingsService {
    pub fn load(path: &Path) -> Self {
        let Ok(json) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str::<SettingsService>(&json).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json.as_bytes());
        }
    }
}
