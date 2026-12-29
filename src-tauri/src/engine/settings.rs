//! Settings and the Models page. A settings change is recorded field by field, like a note; the
//! models library keeps its own history.

use super::{AppInfo, Engine, VaultChanged};
use crate::ai::writing;
use crate::changes::{Change, ChangeCtx};
use crate::error::{AppError, Result};
use crate::look;
use crate::settings::{Appearance, GraphGroup, Settings};
use crate::taxonomy::{self, KindDef, SourceType};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Default, Deserialize)]
pub struct SettingsPatch {
    pub appearance: Option<Appearance>,
    /// New writing guidelines: empty for none, "default" for the built-in ones.
    pub writing_style: Option<String>,
}

/// What a given text is held as.
fn held_style(given: &str) -> Result<Option<String>> {
    let text = given.trim().replace("\r\n", "\n");
    if text.eq_ignore_ascii_case("default") || text == writing::DEFAULT_STYLE {
        return Ok(None);
    }
    if text.chars().count() > writing::MAX_STYLE {
        return Err(AppError::invalid(format!(
            "The writing guidelines may have at most {} characters.",
            writing::MAX_STYLE
        )));
    }
    Ok(Some(text))
}

/// What the window may change. Only what is given changes.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct WindowPatch {
    pub graph_groups: Option<Vec<GraphGroup>>,
    pub kinds: Option<Vec<KindDef>>,
    pub source_types: Option<Vec<SourceType>>,
    pub keep_running: Option<bool>,
    pub notify_finished: Option<bool>,
}

/// The `settings-changed` payload.
#[derive(Serialize)]
pub(super) struct SettingsChanged {
    pub(super) fields: Vec<String>,
    pub(super) source: &'static str,
}

/// The settings as recorded in the history: names in alphabetical order, as earlier records have them.
pub(super) fn as_object(settings: &Settings) -> Result<serde_json::Map<String, Value>> {
    let mut value = serde_json::to_value(settings).unwrap_or_default();
    value.sort_all_objects();
    match value {
        Value::Object(map) => Ok(map),
        _ => Err(AppError::new("io", "The settings could not be compared.")),
    }
}

impl Engine {
    pub fn settings(&self) -> Result<Settings> {
        let mut guard = self.inner.settings.lock().unwrap();
        if guard.is_none() {
            *guard = Some(Settings::load(&self.inner.config_dir)?);
        }
        Ok(self.with_look(guard.as_ref()))
    }

    /// The settings with the look as it is now; it also changes from the window and from outside.
    pub(super) fn with_look(&self, settings: Option<&Settings>) -> Settings {
        Settings {
            appearance: look::read(&self.inner.look),
            ..settings.cloned().unwrap_or_default()
        }
    }

    /// Saves the location chosen at first run. Setting up is not a change that can be undone, so
    /// it is not recorded; every later change of the location is.
    pub(super) fn save_location(&self, location: &str) -> Result<()> {
        self.settings()?;
        {
            let mut guard = self.inner.settings.lock().unwrap();
            let mut new = guard.clone().unwrap_or_default();
            new.location = Some(location.to_string());
            new.save(&self.inner.config_dir)?;
            *guard = Some(new);
        }
        self.emit(
            "settings-changed",
            SettingsChanged {
                fields: vec!["location".into()],
                source: "app",
            },
        );
        Ok(())
    }

    /// The writing guidelines in use, read at each request so that a change counts at once.
    pub fn writing_style(&self) -> String {
        match self.settings() {
            Ok(settings) => settings.style().to_string(),
            Err(_) => writing::DEFAULT_STYLE.to_string(),
        }
    }

    pub(super) fn update_settings(
        &self,
        ctx: &ChangeCtx,
        change: impl FnOnce(&mut Settings),
    ) -> Result<()> {
        self.settings()?;
        let fields = {
            let mut guard = self.inner.settings.lock().unwrap();
            let old = self.with_look(guard.as_ref());
            let mut new = old.clone();
            change(&mut new);
            let before = as_object(&old)?;
            let mut records = Vec::new();
            let mut fields = Vec::new();
            let outcome = (|| -> Result<()> {
                for (field, after) in as_object(&new)? {
                    let Some(before) = before.get(&field).filter(|b| **b != after) else {
                        continue;
                    };
                    records.push(self.inner.log.record(
                        ctx,
                        &Change {
                            kind: "setting".into(),
                            id: field.clone(),
                            before: Some(before.to_string()),
                            after: Some(after.to_string()),
                        },
                    )?);
                    fields.push(field);
                }
                look::change(&self.inner.look, &old.appearance, &new.appearance)?;
                new.save(&self.inner.config_dir)
            })();
            outcome.inspect_err(|_| {
                for record in &records {
                    self.inner.log.retract(*record);
                }
            })?;
            *guard = Some(new);
            fields
        };
        if !fields.is_empty() {
            self.follow_kinds(&fields)?;
            self.emit(
                "settings-changed",
                SettingsChanged {
                    fields,
                    source: "app",
                },
            );
            self.history_changed();
        }
        Ok(())
    }

    pub fn settings_set(&self, ctx: &ChangeCtx, patch: SettingsPatch) -> Result<AppInfo> {
        let style = patch.writing_style.as_deref().map(held_style).transpose()?;
        self.update_settings(ctx, |s| {
            if let Some(style) = style {
                s.writing_style = style;
            }
            if let Some(appearance) = patch.appearance {
                s.appearance = appearance;
            }
        })?;
        self.app_info()
    }

    /// What only the window sets.
    pub fn settings_set_from_window(&self, ctx: &ChangeCtx, patch: WindowPatch) -> Result<AppInfo> {
        let kinds = patch.kinds.map(taxonomy::checked_kinds).transpose()?;
        let types = patch
            .source_types
            .map(taxonomy::checked_source_types)
            .transpose()?;
        self.update_settings(ctx, |s| {
            if let Some(groups) = patch.graph_groups {
                s.graph_groups = groups;
            }
            if let Some(kinds) = kinds {
                s.kinds = kinds;
            }
            if let Some(types) = types {
                s.source_types = types;
            }
            s.keep_running = patch.keep_running.or(s.keep_running);
            s.notify_finished = patch.notify_finished.unwrap_or(s.notify_finished);
        })?;
        self.app_info()
    }

    /// Keeps a shortcut that Windows has accepted.
    pub fn capture_shortcut_set(&self, ctx: &ChangeCtx, shortcut: &str) -> Result<AppInfo> {
        self.update_settings(ctx, |s| s.capture_shortcut = shortcut.to_string())?;
        self.app_info()
    }

    /// After a change of the settings: the open notes are sorted by the kinds as they are now.
    pub(super) fn follow_kinds(&self, fields: &[String]) -> Result<()> {
        if !fields.iter().any(|f| f == "kinds") {
            return Ok(());
        }
        let kinds = self.settings()?.kinds;
        if let Some(ws) = self.inner.workspace.lock().unwrap().as_mut() {
            ws.index.set_kinds(kinds);
        }
        self.emit(
            "vault-changed",
            VaultChanged {
                paths: Vec::new(),
                full: true,
                source: "app",
            },
        );
        Ok(())
    }

    /// The Models page's commands, over the folder all the owner's apps share.
    pub async fn models_ui(&self, cmd: &str, args: Value) -> Result<Value> {
        self.inner.model.ui(cmd, args).await
    }
}
