//! App settings: a JSON file in the config directory. It holds no key and no model choice; those
//! are the shared models library's.

use crate::error::{AppError, Result};
use crate::vault;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;

const FILE: &str = "settings.json";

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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum GraphGroupKind {
    Tag,
    Type,
}

/// Notes the graph shows in one colour: those with a tag or of a type.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GraphGroup {
    pub kind: GraphGroupKind,
    pub value: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub recent_vaults: Vec<String>,
    pub last_vault: Option<String>,
    /// Where new vaults are created by default.
    pub vault_parent: String,
    pub appearance: Appearance,
    /// Whether Franziska, the owner's assistant application, can reach Engram.
    pub franziska_access: bool,
    pub graph_groups: Vec<GraphGroup>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            recent_vaults: Vec::new(),
            last_vault: None,
            vault_parent: "C:\\Knowledge".into(),
            appearance: Appearance::default(),
            franziska_access: true,
            graph_groups: Vec::new(),
        }
    }
}

impl Settings {
    /// A missing file gives the defaults. A file that exists but cannot be read is an error, so
    /// that it is never overwritten with defaults.
    pub fn load(dir: &Path) -> Result<Settings> {
        let path = dir.join(FILE);
        let unreadable = |cause: String| {
            AppError::new(
                "settings",
                format!(
                    "The settings file {} could not be read: {cause}. Correct or remove it, then try again.",
                    path.display()
                ),
            )
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
            Err(e) => return Err(unreadable(e.to_string())),
        };
        // Some Windows editors put a byte order mark in front.
        serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|e| unreadable(e.to_string()))
    }

    /// Replaces the file atomically: a temp file beside it, then a rename over it.
    pub fn save(&self, dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir)?;
        let text =
            serde_json::to_string_pretty(self).map_err(|e| AppError::new("io", e.to_string()))?;
        let temp = dir.join(format!("{FILE}.{}.tmp", std::process::id()));
        let written = (|| -> std::io::Result<()> {
            let mut file = std::fs::File::create(&temp)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            drop(file);
            vault::retry(|| std::fs::rename(&temp, dir.join(FILE)))
        })();
        written.inspect_err(|_| {
            let _ = std::fs::remove_file(&temp);
        })?;
        Ok(())
    }

    pub fn remember_vault(&mut self, path: &str) {
        self.recent_vaults.retain(|p| !p.eq_ignore_ascii_case(path));
        self.recent_vaults.insert(0, path.to_string());
        self.recent_vaults.truncate(8);
        self.last_vault = Some(path.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_without_key() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::load(dir.path()).unwrap();
        assert_eq!(settings, Settings::default());
        settings.remember_vault("C:\\Knowledge\\A");
        settings.remember_vault("C:\\Knowledge\\B");
        settings.remember_vault("c:\\knowledge\\a");
        settings.save(dir.path()).unwrap();
        let loaded = Settings::load(dir.path()).unwrap();
        assert_eq!(
            loaded.recent_vaults,
            vec!["c:\\knowledge\\a", "C:\\Knowledge\\B"]
        );
        let text = std::fs::read_to_string(dir.path().join("settings.json"))
            .unwrap()
            .to_lowercase();
        for word in ["key", "secret", "token", "provider", "model"] {
            assert!(!text.contains(word), "{word}");
        }
        // Unknown and missing fields are tolerated, so a file from an earlier version still loads.
        std::fs::write(
            dir.path().join("settings.json"),
            "{\"vault_parent\":\"D:\\\\K\",\"extra\":1}",
        )
        .unwrap();
        assert_eq!(Settings::load(dir.path()).unwrap().vault_parent, "D:\\K");
    }

    #[test]
    fn settings_broken_file_is_an_error_and_stays() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(dir.path()).unwrap(), Settings::default());
        let file = dir.path().join("settings.json");
        std::fs::write(&file, "{\"vault_parent\":").unwrap();
        let err = Settings::load(dir.path()).unwrap_err();
        assert_eq!(err.kind, "settings");
        assert!(err.message.contains("settings.json"));
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "{\"vault_parent\":"
        );
        std::fs::write(&file, "\u{feff}{}").unwrap();
        assert_eq!(Settings::load(dir.path()).unwrap(), Settings::default());
        // Saving leaves only the settings file behind.
        Settings::default().save(dir.path()).unwrap();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
