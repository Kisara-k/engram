//! How the window looks: theme-kit's store, kept in `appearance.toml` beside the settings. The
//! Assistant and a connected agent see three of its settings under the names they had in `settings.json`.

use crate::error::{AppError, Result};
use crate::settings::{Appearance, Settings};
use serde_json::{Map, Value, json};
use std::path::Path;
use std::sync::Arc;
use theme_kit::Store;

const MANIFEST: &str = include_str!("../../theme-kit.json");

/// Opens the store of a config directory and takes over what an earlier settings file held.
pub fn open(dir: &Path) -> Arc<Store> {
    // Tests stay out of the presets all the owner's apps share.
    #[cfg(test)]
    let store = Store::with_dirs(MANIFEST, dir, dir.join("presets"));
    #[cfg(not(test))]
    let store = Store::with_dir(MANIFEST, dir);
    let store = Arc::new(store.expect("theme-kit.json is part of the build"));
    take_over(&store, dir);
    store
}

/// Once: a saved look leaves `settings.json`, which no longer holds one.
fn take_over(store: &Store, dir: &Path) {
    let Ok(Some(held)) = Settings::held_appearance(dir) else {
        return;
    };
    // One at a time, so that a value that is no colour does not keep the others from moving.
    let moved = store.app_file().exists()
        || patches(&Appearance::default(), &held)
            .into_iter()
            .all(|(key, value)| match patch(store, key, value) {
                Ok(()) => true,
                Err(e) => e.kind == "invalid",
            });
    if moved && let Ok(settings) = Settings::load(dir) {
        let _ = settings.save(dir);
    }
}

fn patch(store: &Store, key: &str, value: Value) -> Result<()> {
    let settings = Map::from_iter([(key.to_string(), value)]);
    Ok(store.patch(&json!({ "settings": settings }))?)
}

/// The store's settings that turn one look into another.
fn patches(old: &Appearance, new: &Appearance) -> Vec<(&'static str, Value)> {
    let mut out = Vec::new();
    if new.accent != old.accent {
        out.push(("accent", json!(new.accent)));
    }
    if new.base_tint != old.base_tint {
        out.push(("surface", json!(new.base_tint)));
    }
    if new.solid != old.solid {
        out.push((
            "transparency",
            json!(if new.solid { "off" } else { "system" }),
        ));
    }
    out
}

pub fn read(store: &Store) -> Appearance {
    let values = serde_json::to_value(store.state().values).unwrap_or_default();
    let text = |key: &str| values[key].as_str().unwrap_or_default().to_string();
    Appearance {
        base_tint: text("surface"),
        accent: text("accent"),
        solid: values["transparency"] == "off",
    }
}

/// Changes what differs between the two and leaves every other setting alone.
pub fn change(store: &Store, old: &Appearance, new: &Appearance) -> Result<()> {
    let changes = patches(old, new);
    if changes.is_empty() {
        return Ok(());
    }
    let settings: Map<String, Value> = changes
        .into_iter()
        .map(|(key, value)| (key.to_string(), value))
        .collect();
    Ok(store.patch(&json!({ "settings": settings }))?)
}

impl From<theme_kit::Error> for AppError {
    fn from(e: theme_kit::Error) -> Self {
        match e {
            theme_kit::Error::Invalid(message) => AppError::invalid(message),
            other => AppError::new("io", other.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn with_settings(text: &str) -> (tempfile::TempDir, Arc<Store>) {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("settings.json"), text).unwrap();
        let store = open(dir.path());
        (dir, store)
    }

    #[test]
    fn look_takes_an_earlier_appearance_over_once() {
        let (dir, store) = with_settings(
            r##"{"location":"C:\\K","appearance":{"base_tint":"#3d5a80","accent":"nonsense","solid":true}}"##,
        );
        let expected = Appearance {
            base_tint: "#3d5a80".into(),
            accent: "#5fd3a8".into(),
            solid: true,
        };
        assert_eq!(read(&store), expected);
        let saved = fs::read_to_string(dir.path().join("settings.json")).unwrap();
        assert!(!saved.contains("appearance") && saved.contains("C:\\\\K"));

        // A later start changes nothing, also when an older Engram wrote its look again.
        let before = fs::read_to_string(store.app_file()).unwrap();
        fs::write(
            dir.path().join("settings.json"),
            r##"{"appearance":{"accent":"#ff0000"}}"##,
        )
        .unwrap();
        assert_eq!(read(&open(dir.path())), expected);
        assert_eq!(fs::read_to_string(store.app_file()).unwrap(), before);
    }

    #[test]
    fn look_leaves_the_defaults_and_a_broken_settings_file_alone() {
        let (_dir, store) = with_settings(r#"{"appearance":{}}"#);
        assert_eq!(read(&store), Appearance::default());
        assert!(!store.app_file().exists());
        let (dir, store) = with_settings("{\"appearance\":");
        assert_eq!(read(&store), Appearance::default());
        assert_eq!(
            fs::read_to_string(dir.path().join("settings.json")).unwrap(),
            "{\"appearance\":"
        );
    }

    #[test]
    fn look_changes_only_what_differs() {
        let dir = tempfile::tempdir().unwrap();
        let store = open(dir.path());
        patch(&store, "transparency", json!("on")).unwrap();
        patch(&store, "radius", json!(3)).unwrap();
        let old = read(&store);
        let new = Appearance {
            accent: "#ff0000".into(),
            ..old.clone()
        };
        change(&store, &old, &new).unwrap();
        assert_eq!(read(&store), new);
        let values = serde_json::to_value(store.state().values).unwrap();
        assert_eq!(values["transparency"], "on");
        assert_eq!(values["radius"], 3);
        let unfit = Appearance {
            accent: "red".into(),
            ..new.clone()
        };
        assert_eq!(change(&store, &new, &unfit).unwrap_err().kind, "invalid");
        assert_eq!(read(&store), new);
    }
}
