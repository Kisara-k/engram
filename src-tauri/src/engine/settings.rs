//! Settings and the provider key. A settings change is recorded field by field, like a note.

use super::{AppInfo, Engine};
use crate::ai::provider::OpenAiCompatible;
use crate::changes::{Change, ChangeCtx};
use crate::error::{AppError, Result};
use crate::settings::{self, Appearance, ProviderSettings, Settings};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Default, Deserialize)]
pub struct SettingsPatch {
    pub provider: Option<ProviderSettings>,
    pub appearance: Option<Appearance>,
    pub vault_parent: Option<String>,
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
        self.update_settings(ctx, |s| {
            if let Some(mut provider) = patch.provider {
                provider.base_url = provider.base_url.trim().to_string();
                provider.model = provider.model.trim().to_string();
                s.provider = provider;
            }
            if let Some(appearance) = patch.appearance {
                s.appearance = appearance;
            }
            if let Some(parent) = patch.vault_parent {
                s.vault_parent = parent;
            }
        })?;
        self.app_info()
    }

    /// The key lives in the credential store, so it is not a recorded change.
    pub fn provider_set_key(&self, key: &str) -> Result<AppInfo> {
        settings::key_set(&self.inner.key_service, key)?;
        self.app_info()
    }

    /// Lists the endpoint's models; proves the address and key work. The model need not be chosen yet.
    pub async fn provider_test(&self, base_url: &str) -> Result<Vec<String>> {
        if base_url.trim().is_empty() {
            return Err(AppError::invalid(
                "Enter the address of the model provider first.",
            ));
        }
        OpenAiCompatible::new(base_url, "", settings::key_get(&self.inner.key_service))
            .models()
            .await
    }

    pub(super) fn provider(&self) -> Result<OpenAiCompatible> {
        let settings = self.settings()?;
        if !settings.ai_ready() {
            return Err(AppError::new(
                "ai_off",
                "No AI model is configured. Add one in Settings.",
            ));
        }
        Ok(OpenAiCompatible::new(
            &settings.provider.base_url,
            &settings.provider.model,
            settings::key_get(&self.inner.key_service),
        ))
    }
}
