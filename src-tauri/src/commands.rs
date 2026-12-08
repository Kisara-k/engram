//! Tauri commands and events: the only module that knows Tauri. Holds the open workspace and the
//! running jobs. No lock is ever held across an await.

use crate::ai::ask::{self, Answer, Suggestion};
use crate::ai::ingest::{self, ApplyReport, Proposal, SectionResult};
use crate::ai::provider::{self, OpenAiCompatible};
use crate::ai::readers::{self, Section, SourceDoc};
use crate::error::{AppError, Result};
use crate::index::{Change, Connections, Graph, Health, Index, NoteMeta, SearchHit, TagCount};
use crate::notes::{self, NoteDoc, RenameReport, Workspace};
use crate::settings::{self, Appearance, ProviderSettings, Settings};
use crate::vault::{self, Vault};
use crate::watch::{self, VaultWatcher};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};
use tokio_util::sync::CancellationToken;

type Shared<T> = Arc<Mutex<T>>;

struct Job {
    title: String,
    author: Option<String>,
    kind: String,
    status: &'static str,
    total: usize,
    sections: Vec<SectionResult>,
    sections_text: Vec<Section>,
    cancel: CancellationToken,
}

#[derive(Serialize, Clone)]
pub struct JobView {
    id: String,
    title: String,
    status: &'static str,
    total: usize,
    done: usize,
    proposal: Proposal,
}

pub struct AppState {
    config_dir: PathBuf,
    key_service: String,
    settings: Mutex<Settings>,
    workspace: Shared<Option<Workspace>>,
    watcher: Mutex<Option<VaultWatcher>>,
    docs: Mutex<HashMap<String, SourceDoc>>,
    jobs: Shared<HashMap<String, Job>>,
    asks: Mutex<HashMap<String, CancellationToken>>,
    counter: AtomicU64,
}

impl AppState {
    pub fn new(config_dir: PathBuf, identifier: &str) -> AppState {
        AppState {
            settings: Mutex::new(Settings::load(&config_dir)),
            key_service: identifier.replace("studio.engram.desktop", "engram"),
            config_dir,
            workspace: Arc::default(),
            watcher: Mutex::default(),
            docs: Mutex::default(),
            jobs: Arc::default(),
            asks: Mutex::default(),
            counter: AtomicU64::new(1),
        }
    }

    fn next_id(&self, prefix: &str) -> String {
        format!("{prefix}{}", self.counter.fetch_add(1, Ordering::Relaxed))
    }

    fn with_ws<T>(&self, f: impl FnOnce(&mut Workspace) -> Result<T>) -> Result<T> {
        let mut guard = self.workspace.lock().unwrap();
        f(guard.as_mut().ok_or_else(AppError::no_vault)?)
    }

    fn provider(&self) -> Result<OpenAiCompatible> {
        let settings = self.settings.lock().unwrap().clone();
        if !settings.ai_ready() {
            return Err(AppError::new(
                "ai_off",
                "No AI model is configured. Add one in Settings.",
            ));
        }
        Ok(OpenAiCompatible::new(
            &settings.provider.base_url,
            &settings.provider.model,
            settings::key_get(&self.key_service),
        ))
    }

    fn update_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<()> {
        let mut settings = self.settings.lock().unwrap();
        change(&mut settings);
        settings.save(&self.config_dir)
    }
}

#[derive(Serialize)]
pub struct VaultInfo {
    root: String,
    name: String,
    notes: usize,
}

#[derive(Serialize)]
pub struct AppInfo {
    settings: Settings,
    has_key: bool,
    ai_ready: bool,
    vault: Option<VaultInfo>,
}

#[derive(Serialize, Clone)]
struct VaultChanged {
    paths: Vec<String>,
    /// True when the whole vault was rescanned (folders moved, or events were lost).
    full: bool,
}

fn vault_info(ws: &Workspace) -> VaultInfo {
    VaultInfo {
        root: ws.vault.root().display().to_string(),
        name: ws.vault.name(),
        notes: ws.index.len(),
    }
}

fn app_info(state: &AppState) -> AppInfo {
    let settings = state.settings.lock().unwrap().clone();
    AppInfo {
        has_key: settings::key_get(&state.key_service).is_some(),
        ai_ready: settings.ai_ready(),
        vault: state.workspace.lock().unwrap().as_ref().map(vault_info),
        settings,
    }
}

/// Applies watcher events to the index and tells the UI which notes changed.
fn on_disk_change(
    app: &AppHandle,
    workspace: &Shared<Option<Workspace>>,
    paths: Option<Vec<PathBuf>>,
) {
    let mut guard = workspace.lock().unwrap();
    let Some(ws) = guard.as_mut() else { return };
    let mut changed: Vec<String> = Vec::new();
    let mut rescan = paths.is_none();
    for abs in paths.unwrap_or_default() {
        let Some(rel) = ws.vault.rel(&abs) else {
            continue;
        };
        if rel.split('/').any(|part| part.starts_with('.')) {
            continue;
        }
        if vault::is_note_path(&rel) {
            match ws.index.update_file(&ws.vault, &rel) {
                Ok(Change::Unchanged) | Err(_) => {}
                Ok(_) => changed.push(rel),
            }
        } else if abs.is_dir() || !abs.exists() {
            // A folder was created, moved or removed: note paths may have changed wholesale.
            rescan = true;
        }
    }
    if rescan && let Ok(index) = Index::build(&ws.vault) {
        ws.index = index;
    }
    drop(guard);
    if rescan || !changed.is_empty() {
        let _ = app.emit(
            "vault-changed",
            VaultChanged {
                paths: changed,
                full: rescan,
            },
        );
    }
}

async fn open_workspace(
    app: &AppHandle,
    state: &AppState,
    root: PathBuf,
    create: bool,
) -> Result<VaultInfo> {
    let ws = tauri::async_runtime::spawn_blocking(move || -> Result<Workspace> {
        let vault = if create {
            Vault::create(&root)?
        } else {
            Vault::open(&root)?
        };
        Workspace::open(vault)
    })
    .await
    .map_err(|e| AppError::new("io", format!("The vault could not be opened: {e}")))??;
    let info = vault_info(&ws);
    let root = ws.vault.root().to_path_buf();
    *state.watcher.lock().unwrap() = None;
    *state.workspace.lock().unwrap() = Some(ws);
    let (handle, shared) = (app.clone(), state.workspace.clone());
    *state.watcher.lock().unwrap() =
        watch::watch(&root, move |paths| on_disk_change(&handle, &shared, paths)).ok();
    state.update_settings(|s| s.remember_vault(&info.root))?;
    Ok(info)
}

#[tauri::command]
pub async fn app_start(app: AppHandle, state: State<'_, AppState>) -> Result<AppInfo> {
    let last = state.settings.lock().unwrap().last_vault.clone();
    let open = state.workspace.lock().unwrap().is_some();
    if let Some(path) = last.filter(|_| !open)
        && Path::new(&path).is_dir()
    {
        let _ = open_workspace(&app, &state, PathBuf::from(path), false).await;
    }
    Ok(app_info(&state))
}

#[tauri::command]
pub async fn vault_open(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<AppInfo> {
    open_workspace(&app, &state, PathBuf::from(path.trim()), false).await?;
    Ok(app_info(&state))
}

#[tauri::command]
pub async fn vault_create(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<AppInfo> {
    let path = PathBuf::from(path.trim());
    if !path.is_absolute() {
        return Err(AppError::invalid("Give the full path of the vault folder."));
    }
    open_workspace(&app, &state, path, true).await?;
    Ok(app_info(&state))
}

#[tauri::command]
pub fn vault_close(state: State<'_, AppState>) -> Result<AppInfo> {
    *state.watcher.lock().unwrap() = None;
    *state.workspace.lock().unwrap() = None;
    state.update_settings(|s| s.last_vault = None)?;
    Ok(app_info(&state))
}

#[derive(Serialize)]
pub struct Listing {
    notes: Vec<NoteMeta>,
    folders: Vec<String>,
    tags: Vec<TagCount>,
}

#[tauri::command]
pub fn notes_list(state: State<'_, AppState>) -> Result<Listing> {
    state.with_ws(|ws| {
        Ok(Listing {
            notes: ws.index.list(),
            folders: ws.vault.list_dirs()?,
            tags: ws.index.tags(),
        })
    })
}

#[tauri::command]
pub fn note_read(state: State<'_, AppState>, path: String) -> Result<NoteDoc> {
    state.with_ws(|ws| ws.read(&path))
}

#[tauri::command]
pub fn note_save(
    state: State<'_, AppState>,
    path: String,
    content: String,
    base_hash: Option<String>,
) -> Result<NoteDoc> {
    state.with_ws(|ws| ws.save(&path, &content, base_hash.as_deref()))
}

#[tauri::command]
pub fn note_create(
    state: State<'_, AppState>,
    folder: String,
    name: String,
    template: Option<String>,
    content: Option<String>,
) -> Result<String> {
    let content = content
        .unwrap_or_else(|| notes::template(template.as_deref().unwrap_or(""), &notes::today()));
    state.with_ws(|ws| ws.create(&folder, &name, &content))
}

#[tauri::command]
pub fn note_rename(state: State<'_, AppState>, from: String, to: String) -> Result<RenameReport> {
    state.with_ws(|ws| ws.rename(&from, &to))
}

#[tauri::command]
pub fn note_delete(state: State<'_, AppState>, path: String) -> Result<String> {
    state.with_ws(|ws| ws.delete(&path))
}

#[tauri::command]
pub fn note_append(state: State<'_, AppState>, path: String, text: String) -> Result<()> {
    state.with_ws(|ws| ws.append(&path, &text))
}

#[tauri::command]
pub fn folder_create(state: State<'_, AppState>, path: String) -> Result<()> {
    state.with_ws(|ws| ws.vault.create_dir(&path))
}

#[tauri::command]
pub fn folder_rename(state: State<'_, AppState>, from: String, to: String) -> Result<()> {
    state.with_ws(|ws| ws.rename_folder(&from, &to))
}

#[tauri::command]
pub fn folder_delete(state: State<'_, AppState>, path: String) -> Result<()> {
    state.with_ws(|ws| ws.vault.remove_empty_dir(&path))
}

#[tauri::command]
pub fn daily_note(state: State<'_, AppState>) -> Result<String> {
    state.with_ws(|ws| ws.daily(&notes::today()))
}

#[tauri::command]
pub fn search(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<SearchHit>> {
    state.with_ws(|ws| Ok(ws.index.search(&query, limit.unwrap_or(30))))
}

#[tauri::command]
pub fn connections(state: State<'_, AppState>, path: String) -> Result<Connections> {
    state.with_ws(|ws| {
        ws.index
            .connections(&path)
            .ok_or_else(|| AppError::not_found(format!("{path} is not in the vault.")))
    })
}

#[tauri::command]
pub fn graph(state: State<'_, AppState>) -> Result<Graph> {
    state.with_ws(|ws| Ok(ws.index.graph()))
}

#[tauri::command]
pub fn health(state: State<'_, AppState>) -> Result<Health> {
    state.with_ws(|ws| Ok(ws.index.health()))
}

#[tauri::command]
pub fn resolve_link(
    state: State<'_, AppState>,
    target: String,
    from: String,
) -> Result<Option<String>> {
    state.with_ws(|ws| Ok(ws.index.resolve(&target, &from)))
}

#[derive(Deserialize)]
pub struct SettingsPatch {
    provider: Option<ProviderSettings>,
    appearance: Option<Appearance>,
    vault_parent: Option<String>,
}

#[tauri::command]
pub fn settings_set(state: State<'_, AppState>, patch: SettingsPatch) -> Result<AppInfo> {
    state.update_settings(|s| {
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
    Ok(app_info(&state))
}

#[tauri::command]
pub fn provider_set_key(state: State<'_, AppState>, key: String) -> Result<AppInfo> {
    settings::key_set(&state.key_service, &key)?;
    Ok(app_info(&state))
}

/// Lists the endpoint's models; proves the address and key work. The model need not be chosen yet.
#[tauri::command]
pub async fn provider_test(state: State<'_, AppState>, base_url: String) -> Result<Vec<String>> {
    if base_url.trim().is_empty() {
        return Err(AppError::invalid(
            "Enter the address of the model provider first.",
        ));
    }
    OpenAiCompatible::new(&base_url, "", settings::key_get(&state.key_service))
        .models()
        .await
}

#[derive(Serialize)]
pub struct SectionOutline {
    title: String,
    words: usize,
}

#[derive(Serialize)]
pub struct DocOutline {
    doc_id: String,
    title: String,
    author: Option<String>,
    kind: String,
    sections: Vec<SectionOutline>,
}

/// Reads a source (a picked file, or pasted text) and returns its outline for the user to choose from.
#[tauri::command]
pub async fn ingest_preview(
    state: State<'_, AppState>,
    path: Option<String>,
    title: Option<String>,
    text: Option<String>,
) -> Result<DocOutline> {
    let doc = match (path, text) {
        (Some(path), _) => {
            tauri::async_runtime::spawn_blocking(move || readers::read_file(Path::new(&path)))
                .await
                .map_err(|e| AppError::new("io", format!("The file could not be read: {e}")))??
        }
        (None, Some(text)) if !text.trim().is_empty() => {
            readers::from_text(title.as_deref().unwrap_or(""), &text)
        }
        _ => return Err(AppError::invalid("Choose a file or paste some text.")),
    };
    let outline = DocOutline {
        doc_id: state.next_id("doc"),
        title: doc.title.clone(),
        author: doc.author.clone(),
        kind: doc.kind.clone(),
        sections: doc
            .sections
            .iter()
            .map(|s| SectionOutline {
                title: s.title.clone(),
                words: s.text.split_whitespace().count(),
            })
            .collect(),
    };
    let mut docs = state.docs.lock().unwrap();
    docs.clear();
    docs.insert(outline.doc_id.clone(), doc);
    Ok(outline)
}

fn job_view(id: &str, job: &Job) -> JobView {
    JobView {
        id: id.to_string(),
        title: job.title.clone(),
        status: job.status,
        total: job.total,
        done: job.sections.len(),
        proposal: Proposal {
            title: job.title.clone(),
            author: job.author.clone(),
            kind: job.kind.clone(),
            sections: job.sections.clone(),
        },
    }
}

#[derive(Deserialize)]
pub struct IngestRequest {
    doc_id: String,
    sections: Vec<usize>,
    title: String,
    author: Option<String>,
    kind: String,
    guidance: Option<String>,
}

/// Starts extraction in the background. Progress arrives as `ingest-progress` events carrying the job.
#[tauri::command]
pub fn ingest_start(
    app: AppHandle,
    state: State<'_, AppState>,
    request: IngestRequest,
) -> Result<JobView> {
    let provider = state.provider()?;
    state.with_ws(|_| Ok(()))?;
    let doc = state
        .docs
        .lock()
        .unwrap()
        .get(&request.doc_id)
        .cloned()
        .ok_or_else(|| AppError::not_found("That source is no longer loaded. Add it again."))?;
    let mut picked: Vec<Section> = request
        .sections
        .iter()
        .filter_map(|i| doc.sections.get(*i).cloned())
        .collect();
    if picked.is_empty() {
        return Err(AppError::invalid("Choose at least one section."));
    }
    let title = if request.title.trim().is_empty() {
        doc.title.clone()
    } else {
        request.title.trim().to_string()
    };
    // Section titles are headings in the source note; keep them distinct and non-empty.
    for (i, section) in picked.iter_mut().enumerate() {
        if section.title.trim().is_empty() {
            section.title = format!("Section {}", i + 1);
        }
    }
    let id = state.next_id("job");
    let cancel = CancellationToken::new();
    let job = Job {
        title: title.clone(),
        author: request.author.filter(|a| !a.trim().is_empty()),
        kind: request.kind,
        status: "running",
        total: picked.len(),
        sections: Vec::new(),
        sections_text: picked.clone(),
        cancel: cancel.clone(),
    };
    let view = job_view(&id, &job);
    state.jobs.lock().unwrap().insert(id.clone(), job);

    let (jobs, workspace, guidance, job_id) = (
        state.jobs.clone(),
        state.workspace.clone(),
        request.guidance.unwrap_or_default(),
        id,
    );
    tauri::async_runtime::spawn(async move {
        let context = move |text: &str| {
            workspace
                .lock()
                .unwrap()
                .as_ref()
                .map(|ws| ingest::context_for(&ws.index, text))
                .unwrap_or_default()
        };
        let provider = &provider;
        let (title, guidance, cancel, context) = (&title, &guidance, &cancel, &context);
        let mut results = futures_util::stream::iter(picked.into_iter().enumerate())
            .map(|(i, section)| async move {
                (
                    i,
                    ingest::extract_section(provider, title, &section, context, guidance, cancel)
                        .await,
                )
            })
            .buffer_unordered(3);
        let mut finished: Vec<(usize, SectionResult)> = Vec::new();
        let mut cancelled = false;
        while let Some((i, outcome)) = results.next().await {
            match outcome {
                Ok(result) => finished.push((i, result)),
                Err(_) => cancelled = true,
            }
            finished.sort_by_key(|(i, _)| *i);
            let mut guard = jobs.lock().unwrap();
            let Some(job) = guard.get_mut(&job_id) else {
                return;
            };
            job.sections = finished.iter().map(|(_, r)| r.clone()).collect();
            let _ = app.emit("ingest-progress", job_view(&job_id, job));
        }
        let mut guard = jobs.lock().unwrap();
        if let Some(job) = guard.get_mut(&job_id) {
            job.status = if cancelled { "cancelled" } else { "done" };
            let _ = app.emit("ingest-progress", job_view(&job_id, job));
        }
    });
    Ok(view)
}

#[tauri::command]
pub fn ingest_get(state: State<'_, AppState>, job_id: String) -> Result<JobView> {
    let jobs = state.jobs.lock().unwrap();
    jobs.get(&job_id)
        .map(|job| job_view(&job_id, job))
        .ok_or_else(|| AppError::not_found("That ingestion no longer exists."))
}

#[tauri::command]
pub fn ingest_cancel(state: State<'_, AppState>, job_id: String) -> Result<()> {
    if let Some(job) = state.jobs.lock().unwrap().get(&job_id) {
        job.cancel.cancel();
    }
    Ok(())
}

#[tauri::command]
pub fn ingest_discard(state: State<'_, AppState>, job_id: String) -> Result<()> {
    if let Some(job) = state.jobs.lock().unwrap().remove(&job_id) {
        job.cancel.cancel();
    }
    Ok(())
}

/// Writes the reviewed proposal. The job is kept when writing fails, so nothing reviewed is lost.
#[tauri::command]
pub fn ingest_apply(
    state: State<'_, AppState>,
    job_id: String,
    proposal: Proposal,
) -> Result<ApplyReport> {
    let sections_text = {
        let jobs = state.jobs.lock().unwrap();
        let job = jobs
            .get(&job_id)
            .ok_or_else(|| AppError::not_found("That ingestion no longer exists."))?;
        if job.status == "running" {
            return Err(AppError::invalid(
                "Wait until extraction has finished, or stop it first.",
            ));
        }
        job.sections_text.clone()
    };
    let report =
        state.with_ws(|ws| ingest::apply(ws, &sections_text, &proposal, &notes::today()))?;
    state.jobs.lock().unwrap().remove(&job_id);
    Ok(report)
}

#[derive(Serialize, Clone)]
struct AskDelta {
    id: String,
    text: String,
}

#[tauri::command]
pub async fn ask(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    question: String,
    history: Vec<(String, String)>,
) -> Result<Answer> {
    let provider = state.provider()?;
    let sources = state.with_ws(|ws| Ok(ask::retrieve(ws, &question, 8)))?;
    let cancel = CancellationToken::new();
    state
        .asks
        .lock()
        .unwrap()
        .insert(id.clone(), cancel.clone());
    let emit_id = id.clone();
    let mut sink = move |text: &str| {
        let _ = app.emit(
            "ask-delta",
            AskDelta {
                id: emit_id.clone(),
                text: text.to_string(),
            },
        );
    };
    let outcome = ask::answer(&provider, &question, &history, sources, &mut sink, cancel).await;
    state.asks.lock().unwrap().remove(&id);
    outcome
}

#[tauri::command]
pub fn ask_cancel(state: State<'_, AppState>, id: String) -> Result<()> {
    if let Some(cancel) = state.asks.lock().unwrap().get(&id) {
        cancel.cancel();
    }
    Ok(())
}

#[tauri::command]
pub async fn suggest_connections(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<Suggestion>> {
    let provider = state.provider()?;
    let (messages, candidates) = state.with_ws(|ws| ask::suggestion_request(ws, &path))?;
    let answer = provider::complete(&provider, messages, &CancellationToken::new()).await?;
    Ok(ask::parse_suggestions(&answer, &candidates))
}

#[tauri::command]
pub fn supported_sources() -> Vec<&'static str> {
    readers::SUPPORTED.to_vec()
}
