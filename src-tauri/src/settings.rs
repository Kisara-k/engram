//! App settings: a JSON file in the config directory. It holds no key and no model choice; those
//! are the shared models library's.

use crate::ai::writing;
use crate::error::{AppError, Result};
use crate::taxonomy::{self, KindDef, SourceType};
use crate::vault;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;

const FILE: &str = "settings.json";

/// The part of the look the Assistant and a connected agent can change (`look`).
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
    /// The folder of the second brain: set up once, afterwards only moved. An earlier settings file
    /// names it `last_vault`.
    #[serde(alias = "last_vault")]
    pub location: Option<String>,
    /// Read from the look's own store each time, never kept in this file.
    pub appearance: Appearance,
    /// Whether a connected agent can reach Engram.
    #[serde(alias = "franziska_access")]
    pub agent_access: bool,
    /// Whether closing the window leaves Engram running in the tray; `None` until the owner was
    /// asked, the first time they close it.
    pub keep_running: Option<bool>,
    /// Whether Windows tells of finished work while Engram is not in front.
    pub notify_finished: bool,
    /// Opens the capture window from any program (`outside::shortcut`).
    pub capture_shortcut: String,
    pub graph_groups: Vec<GraphGroup>,
    /// The kinds of notes beside the ones that are always there (R51).
    pub kinds: Vec<KindDef>,
    pub source_types: Vec<SourceType>,
    /// The writing guidelines the reader set: `None` means the built-in ones, so that a better
    /// default reaches them; empty means none.
    pub writing_style: Option<String>,
}

impl Settings {
    /// The guidelines in use.
    pub fn style(&self) -> &str {
        self.writing_style
            .as_deref()
            .unwrap_or(writing::DEFAULT_STYLE)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            location: None,
            appearance: Appearance::default(),
            agent_access: true,
            keep_running: None,
            notify_finished: true,
            capture_shortcut: crate::outside::shortcut::DEFAULT.into(),
            graph_groups: Vec::new(),
            kinds: taxonomy::default_kinds(),
            source_types: taxonomy::default_source_types(),
            writing_style: None,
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

    /// The look an earlier version kept in this file, when it still holds one (`look`).
    pub fn held_appearance(dir: &Path) -> Result<Option<Appearance>> {
        #[derive(Deserialize)]
        struct Held {
            appearance: Option<Appearance>,
        }
        Self::load(dir)?;
        let Ok(text) = std::fs::read_to_string(dir.join(FILE)) else {
            return Ok(None);
        };
        Ok(
            serde_json::from_str::<Held>(text.trim_start_matches('\u{feff}'))
                .ok()
                .and_then(|held| held.appearance),
        )
    }

    /// Replaces the file atomically: a temp file beside it, then a rename over it. The look is not
    /// part of it.
    pub fn save(&self, dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir)?;
        let unfit = |e: serde_json::Error| AppError::new("io", e.to_string());
        let mut fields = serde_json::to_value(self).map_err(unfit)?;
        if let Some(fields) = fields.as_object_mut() {
            fields.remove("appearance");
        }
        let text = serde_json::to_string_pretty(&fields).map_err(unfit)?;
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_without_key() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::load(dir.path()).unwrap();
        assert_eq!(settings, Settings::default());
        settings.location = Some("C:\\Knowledge\\A".into());
        settings.save(dir.path()).unwrap();
        assert_eq!(Settings::load(dir.path()).unwrap(), settings);
        let text = std::fs::read_to_string(dir.path().join("settings.json"))
            .unwrap()
            .to_lowercase();
        for word in ["key", "secret", "token", "provider", "model"] {
            assert!(!text.contains(word), "{word}");
        }
        // Unknown and missing fields are tolerated, so a file from an earlier version still loads.
        std::fs::write(
            dir.path().join("settings.json"),
            "{\"vault_parent\":\"D:\\\\K\",\"recent_vaults\":[],\"last_vault\":\"D:\\\\K\\\\A\",\"franziska_access\":false}",
        )
        .unwrap();
        let old = Settings::load(dir.path()).unwrap();
        assert_eq!(old.location.as_deref(), Some("D:\\K\\A"));
        assert!(!old.agent_access);
    }

    #[test]
    fn settings_broken_file_is_an_error_and_stays() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(dir.path()).unwrap(), Settings::default());
        let file = dir.path().join("settings.json");
        std::fs::write(&file, "{\"location\":").unwrap();
        let err = Settings::load(dir.path()).unwrap_err();
        assert_eq!(err.kind, "settings");
        assert!(err.message.contains("settings.json"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"location\":");
        std::fs::write(&file, "\u{feff}{}").unwrap();
        assert_eq!(Settings::load(dir.path()).unwrap(), Settings::default());
        // Saving leaves only the settings file behind.
        Settings::default().save(dir.path()).unwrap();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
