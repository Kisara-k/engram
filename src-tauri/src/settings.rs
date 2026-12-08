//! App settings (a JSON file in the config directory) and the provider key (Windows Credential
//! Manager). The key never touches the settings file.

use crate::error::{AppError, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProviderSettings {
    pub base_url: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Appearance {
    pub base_tint: String,
    pub accent: String,
    pub solid: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            base_tint: "#1e3a30".into(),
            accent: "#5fd3a8".into(),
            solid: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub recent_vaults: Vec<String>,
    pub last_vault: Option<String>,
    /// Where new vaults are created by default.
    pub vault_parent: String,
    pub provider: ProviderSettings,
    pub appearance: Appearance,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            recent_vaults: Vec::new(),
            last_vault: None,
            vault_parent: "C:\\Knowledge".into(),
            provider: ProviderSettings::default(),
            appearance: Appearance::default(),
        }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Settings {
        std::fs::read_to_string(dir.join("settings.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir)?;
        let text =
            serde_json::to_string_pretty(self).map_err(|e| AppError::new("io", e.to_string()))?;
        std::fs::write(dir.join("settings.json"), text)?;
        Ok(())
    }

    pub fn remember_vault(&mut self, path: &str) {
        self.recent_vaults.retain(|p| !p.eq_ignore_ascii_case(path));
        self.recent_vaults.insert(0, path.to_string());
        self.recent_vaults.truncate(8);
        self.last_vault = Some(path.to_string());
    }

    pub fn ai_ready(&self) -> bool {
        !self.provider.base_url.trim().is_empty() && !self.provider.model.trim().is_empty()
    }
}

const KEY_USER: &str = "provider-key";

pub fn key_get(service: &str) -> Option<String> {
    keyring::Entry::new(service, KEY_USER)
        .ok()?
        .get_password()
        .ok()
        .filter(|k| !k.is_empty())
}

/// Stores the key, or removes it when empty.
pub fn key_set(service: &str, key: &str) -> Result<()> {
    let entry = keyring::Entry::new(service, KEY_USER)
        .map_err(|e| AppError::new("io", format!("The credential store is unavailable: {e}")))?;
    if key.trim().is_empty() {
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::new(
                "io",
                format!("The key could not be removed: {e}"),
            )),
        }
    } else {
        entry
            .set_password(key.trim())
            .map_err(|e| AppError::new("io", format!("The key could not be stored: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_without_key() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::load(dir.path());
        assert_eq!(settings, Settings::default());
        assert!(!settings.ai_ready());
        settings.provider = ProviderSettings {
            base_url: "http://localhost:11434".into(),
            model: "m".into(),
        };
        settings.remember_vault("C:\\Knowledge\\A");
        settings.remember_vault("C:\\Knowledge\\B");
        settings.remember_vault("c:\\knowledge\\a");
        settings.save(dir.path()).unwrap();
        let loaded = Settings::load(dir.path());
        assert_eq!(
            loaded.recent_vaults,
            vec!["c:\\knowledge\\a", "C:\\Knowledge\\B"]
        );
        assert!(loaded.ai_ready());
        let text = std::fs::read_to_string(dir.path().join("settings.json"))
            .unwrap()
            .to_lowercase();
        assert!(!text.contains("key") && !text.contains("secret") && !text.contains("token"));
        // Unknown and missing fields are tolerated.
        std::fs::write(
            dir.path().join("settings.json"),
            "{\"vault_parent\":\"D:\\\\K\",\"extra\":1}",
        )
        .unwrap();
        assert_eq!(Settings::load(dir.path()).vault_parent, "D:\\K");
    }
}
