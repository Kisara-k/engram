//! Settings and the Models page. A settings change is recorded field by field, like a note; the
//! models library keeps its own history.

use super::{AppInfo, Engine};
use crate::ai::writing;
use crate::changes::{Change, ChangeCtx};
use crate::error::{AppError, Result};
use crate::settings::{Appearance, GraphGroup, Settings};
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

/// The `settings-changed` payload.
#[derive(Serialize)]
pub(super) struct SettingsChanged {
    pub(super) fields: Vec<String>,
    pub(super) source: &'static str,
}

fn as_object(settings: &Settings) -> Result<serde_json::Map<String, Value>> {
    match serde_json::to_value(settings) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(AppError::new("io", "The settings could not be compared.")),
    }
}

impl Engine {
    pub fn settings(&self) -> Result<Settings> {
        let mut guard = self.inner.settings.lock().unwrap();
        match &*guard {
            Some(settings) => Ok(settings.clone()),
            None => Ok(guard
                .insert(Settings::load(&self.inner.config_dir)?)
                .clone()),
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
            let old = guard.clone().unwrap_or_default();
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
        self.settings_set_with_groups(ctx, patch, None)
    }

    /// The same, with the graph's colour groups, which only the window sets.
    pub fn settings_set_with_groups(
        &self,
        ctx: &ChangeCtx,
        patch: SettingsPatch,
        graph_groups: Option<Vec<GraphGroup>>,
    ) -> Result<AppInfo> {
        let style = patch.writing_style.as_deref().map(held_style).transpose()?;
        self.update_settings(ctx, |s| {
            if let Some(style) = style {
                s.writing_style = style;
            }
            if let Some(appearance) = patch.appearance {
                s.appearance = appearance;
            }
            if let Some(groups) = graph_groups {
                s.graph_groups = groups;
            }
        })?;
        self.app_info()
    }

    /// The Models page's commands, over the folder all the owner's apps share.
    pub async fn models_ui(&self, cmd: &str, args: Value) -> Result<Value> {
        self.inner.model.ui(cmd, args).await
    }
}
