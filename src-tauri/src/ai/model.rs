//! The one seam to models. The real one is the shared `agent-kit` library, which runs every task on
//! the preset the user chose for it; tests script the answers.

use crate::error::{AppError, Result};
use agent_kit::models::{
    Answer, AnswerRequest, Error, Models, Need, ProviderId, RunOutcome, RunRequest, TaskSpec,
};
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use tokio::sync::Semaphore;

/// Questions, connection suggestions and (later) instructions.
pub const ASSISTANT: &str = "engram.assistant";
/// Turning a source into ideas.
pub const ADD_SOURCE: &str = "engram.add_source";

const APP: &str = "engram";

/// About 50,000 tokens: what a provider whose context is not known is shown of the ideas.
const ROOM: usize = 200_000;

pub type ModelFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

pub trait Model: Send + Sync {
    /// One question, one answer. No tools.
    fn answer<'a>(&'a self, task: &'a str, req: AnswerRequest) -> ModelFuture<'a, Answer>;

    /// An agent run with tools.
    fn run<'a>(&'a self, task: &'a str, req: RunRequest) -> ModelFuture<'a, RunOutcome>;

    /// Says in plain words why a task cannot run, for example that no model is chosen for it.
    fn available(&self, task: &str) -> Result<()>;

    /// The most characters of the list of ideas this task's preset is shown.
    fn room(&self, _task: &str, _preset: Option<&str>) -> usize {
        ROOM
    }

    /// The commands of the Models settings page.
    fn ui<'a>(&'a self, cmd: &'a str, args: Value) -> ModelFuture<'a, Value>;
}

/// The model the app runs on. Tests get a scripted one, so none of them touches the shared folder
/// or a stored key.
pub fn default_model() -> Arc<dyn Model> {
    #[cfg(not(test))]
    return Arc::new(Library::open());
    #[cfg(test)]
    return Arc::new(Scripted::default());
}

fn tasks() -> [TaskSpec; 2] {
    let task = |id: &str, name: &str, description: &str, need: Need| TaskSpec {
        id: id.into(),
        name: name.into(),
        description: description.into(),
        starts_at: "standard".into(),
        needs: vec![need],
    };
    [
        task(
            ASSISTANT,
            "Assistant",
            "Carries out what you ask and answers questions from your notes",
            Need::Tools,
        ),
        task(
            ADD_SOURCE,
            "Add a source",
            "Turns a chapter, article or transcript into ideas",
            Need::Schema,
        ),
    ]
}

/// The library's kinds reach the UI unchanged.
fn plain(e: Error) -> AppError {
    match e {
        Error::Cancelled => AppError::cancelled(),
        e => AppError::new(e.kind(), e.to_string()),
    }
}

/// `agent-kit` models over the folder all the owner's apps share.
pub struct Library {
    models: Result<Models>,
    /// The places at each provider, shared by all sources being added.
    places: [Semaphore; 3],
}

/// Requests of "Add a source" a provider gets at once. Claude runs a program for each, and a local
/// model shares one graphics card.
fn at_once(provider: ProviderId) -> (usize, usize) {
    match provider {
        ProviderId::Claude => (0, 6),
        ProviderId::Openrouter => (1, 8),
        ProviderId::Ollama => (2, 2),
    }
}

impl Library {
    #[cfg_attr(test, allow(dead_code))]
    pub fn open() -> Library {
        Library::over(Models::open(APP).map_err(plain))
    }

    /// A given folder and secret store.
    #[cfg(test)]
    pub fn with(
        dir: std::path::PathBuf,
        secrets: Arc<dyn agent_kit::models::SecretStore>,
    ) -> Library {
        Library::over(Models::with(APP, dir, secrets).map_err(plain))
    }

    fn over(models: Result<Models>) -> Library {
        let places = [
            ProviderId::Claude,
            ProviderId::Openrouter,
            ProviderId::Ollama,
        ]
        .map(|provider| Semaphore::new(at_once(provider).1));
        let library = Library { models, places };
        // Registers the tasks at start. A failure is reported by whatever needs a model next; the
        // rest of the app works without one.
        let _ = library.ready();
        library
    }

    /// Registering is idempotent and keeps the user's choices, so a shared file that was broken or
    /// removed while the app ran heals without a restart.
    fn ready(&self) -> Result<&Models> {
        let models = self.models.as_ref().map_err(Clone::clone)?;
        models.register_tasks(&tasks()).map_err(plain)?;
        Ok(models)
    }
}

impl Model for Library {
    fn answer<'a>(&'a self, task: &'a str, req: AnswerRequest) -> ModelFuture<'a, Answer> {
        Box::pin(async move {
            let models = self.ready()?;
            let _place = match models.resolve(task, req.preset.as_deref()) {
                Ok(resolved) if task == ADD_SOURCE => {
                    let places = &self.places[at_once(resolved.provider).0];
                    tokio::select! {
                        place = places.acquire() => place.ok(),
                        () = req.cancel.cancelled() => return Err(AppError::cancelled()),
                    }
                }
                _ => None,
            };
            let answer = models.answer(task, req).await.map_err(plain)?;
            if answer.structured.is_none() && answer.text.trim().is_empty() {
                return Err(AppError::ai("The model returned an empty answer."));
            }
            Ok(answer)
        })
    }

    fn run<'a>(&'a self, task: &'a str, req: RunRequest) -> ModelFuture<'a, RunOutcome> {
        Box::pin(async move { self.ready()?.run(task, req).await.map_err(plain) })
    }

    fn available(&self, task: &str) -> Result<()> {
        self.ready()?.resolve(task, None).map_err(plain)?;
        Ok(())
    }

    fn room(&self, task: &str, preset: Option<&str>) -> usize {
        let resolved = self
            .ready()
            .and_then(|m| m.resolve(task, preset).map_err(plain));
        match resolved.map(|r| r.provider) {
            // Claude reads far more; a local model runs with a short context unless its own file
            // says otherwise, and cuts what does not fit without saying so.
            Ok(ProviderId::Claude) => 2 * ROOM,
            Ok(ProviderId::Ollama) => ROOM / 8,
            _ => ROOM,
        }
    }

    fn ui<'a>(&'a self, cmd: &'a str, args: Value) -> ModelFuture<'a, Value> {
        Box::pin(async move { self.ready()?.ui(cmd, args).await.map_err(plain) })
    }
}

#[cfg(test)]
pub use scripted::{Reply, Scripted, Turn};

#[cfg(test)]
mod scripted {
    use super::*;
    use agent_kit::ToolResult;
    use agent_kit::models::{Message, Resolved, Role, RunEvent, Stop, Usage};
    use std::collections::VecDeque;
    use std::sync::Mutex;

    #[derive(Clone)]
    pub enum Reply {
        Text(String),
        /// The fixed form, as a provider that honours the schema returns it.
        Structured(Value),
        /// Tool calls made in order by `run`, then the closing text.
        Tools(Vec<(String, Value)>, String),
        /// `run` asks for one turn after another, showing every tool result so far.
        Play(Player),
    }

    pub type Player = Arc<dyn Fn(&[ToolResult]) -> Turn + Send + Sync>;

    /// What a played run does next.
    pub enum Turn {
        Call(String, Value),
        Say(String),
        /// The provider fails.
        Fail(AppError),
        /// Thinks until it is stopped.
        Hang,
    }

    /// What one call asked for.
    #[derive(Clone)]
    pub struct Request {
        pub task: String,
        pub system: String,
        pub messages: Vec<(Role, String)>,
        pub schema: Option<Value>,
    }

    impl Request {
        fn new(task: &str, system: &str, messages: &[Message], schema: &Option<Value>) -> Request {
            Request {
                task: task.into(),
                system: system.into(),
                messages: messages
                    .iter()
                    .map(|m| (m.role, m.content.clone()))
                    .collect(),
                schema: schema.clone(),
            }
        }
    }

    /// Canned answers for automated tests. It is never offered as a connected model.
    #[derive(Default)]
    pub struct Scripted {
        pub script: Mutex<VecDeque<Result<Reply>>>,
        /// Replies chosen by a marker found in the request, for calls that run concurrently.
        pub by_marker: Vec<(String, Result<Reply>)>,
        pub requests: Mutex<Vec<Request>>,
        /// Why no task can run, when set.
        pub unavailable: Option<AppError>,
    }

    impl Scripted {
        pub fn with(replies: Vec<Result<Reply>>) -> Self {
            Scripted {
                script: Mutex::new(replies.into()),
                ..Default::default()
            }
        }

        pub fn replying(replies: Vec<Result<String>>) -> Self {
            Self::with(replies.into_iter().map(|r| r.map(Reply::Text)).collect())
        }

        pub fn matching(by_marker: Vec<(&str, Result<String>)>) -> Self {
            Scripted {
                by_marker: by_marker
                    .into_iter()
                    .map(|(marker, r)| (marker.to_string(), r.map(Reply::Text)))
                    .collect(),
                ..Default::default()
            }
        }

        pub fn request(&self, i: usize) -> Request {
            self.requests.lock().unwrap()[i].clone()
        }

        /// The system text and every message of one call.
        pub fn request_text(&self, i: usize) -> String {
            let request = self.request(i);
            std::iter::once(request.system)
                .chain(request.messages.into_iter().map(|(_, text)| text))
                .collect::<Vec<_>>()
                .join("\n")
        }

        fn take(&self, request: Request) -> Result<Reply> {
            let all: String = request
                .messages
                .iter()
                .map(|(_, text)| text.as_str())
                .collect();
            self.requests.lock().unwrap().push(request);
            match self
                .by_marker
                .iter()
                .find(|(marker, _)| all.contains(marker))
            {
                Some((_, reply)) => reply.clone(),
                None => self
                    .script
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or_else(|| Ok(Reply::Text("(no scripted reply)".into()))),
            }
        }
    }

    fn resolved() -> Resolved {
        Resolved {
            preset: "standard".into(),
            provider: ProviderId::Claude,
            model: "scripted".into(),
            reasoning: None,
        }
    }

    impl Model for Scripted {
        fn answer<'a>(&'a self, task: &'a str, req: AnswerRequest) -> ModelFuture<'a, Answer> {
            Box::pin(async move {
                if req.cancel.is_cancelled() {
                    return Err(AppError::cancelled());
                }
                let asked = Request::new(task, &req.system, &req.messages, &req.schema);
                let (text, structured) = match self.take(asked)? {
                    Reply::Text(text) | Reply::Tools(_, text) => (text, None),
                    Reply::Structured(value) => (value.to_string(), Some(value)),
                    Reply::Play(_) => return Err(AppError::invalid("A played run uses tools.")),
                };
                if let Some(on_text) = &req.on_text {
                    let middle = text
                        .char_indices()
                        .nth(text.chars().count() / 2)
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    on_text(&text[..middle]);
                    on_text(&text[middle..]);
                }
                Ok(Answer {
                    text,
                    structured,
                    usage: Usage::default(),
                    resolved: resolved(),
                })
            })
        }

        fn run<'a>(&'a self, task: &'a str, req: RunRequest) -> ModelFuture<'a, RunOutcome> {
            Box::pin(async move {
                let asked = Request::new(task, &req.system, &req.messages, &req.schema);
                let (calls, mut text, structured, play) = match self.take(asked)? {
                    Reply::Text(text) => (Vec::new(), text, None, None),
                    Reply::Structured(value) => (Vec::new(), value.to_string(), Some(value), None),
                    Reply::Tools(calls, text) => (calls, text, None, None),
                    Reply::Play(play) => (Vec::new(), String::new(), None, Some(play)),
                };
                let emit = |event| {
                    if let Some(on_event) = &req.on_event {
                        on_event(event);
                    }
                };
                let mut steps = 0;
                let mut calls = VecDeque::from(calls);
                let mut results = Vec::new();
                let mut limited = false;
                while !req.cancel.is_cancelled() {
                    let turn = match &play {
                        Some(play) => play(&results),
                        None => match calls.pop_front() {
                            Some((name, args)) => Turn::Call(name, args),
                            None => break,
                        },
                    };
                    match turn {
                        Turn::Call(name, args) => {
                            if steps >= req.limits.max_steps {
                                limited = true;
                                break;
                            }
                            steps += 1;
                            emit(RunEvent::ToolStarted {
                                name: name.clone(),
                                args: args.clone(),
                            });
                            let result = req.tools.call(&name, args).await;
                            emit(RunEvent::ToolFinished {
                                name,
                                is_error: result.is_error,
                            });
                            results.push(result);
                        }
                        Turn::Say(said) => {
                            text = said;
                            break;
                        }
                        Turn::Fail(e) => return Err(e),
                        Turn::Hang => req.cancel.cancelled().await,
                    }
                }
                emit(RunEvent::Text(text.clone()));
                let stop = if req.cancel.is_cancelled() {
                    Stop::Cancelled
                } else if limited {
                    Stop::StepLimit
                } else {
                    Stop::Done
                };
                Ok(RunOutcome {
                    text,
                    structured,
                    stop,
                    steps,
                    usage: Usage::default(),
                    resolved: resolved(),
                })
            })
        }

        fn available(&self, _task: &str) -> Result<()> {
            match &self.unavailable {
                Some(why) => Err(why.clone()),
                None => Ok(()),
            }
        }

        fn ui<'a>(&'a self, cmd: &'a str, _args: Value) -> ModelFuture<'a, Value> {
            Box::pin(async move {
                Err(AppError::invalid(format!(
                    "A scripted model has no Models page: {cmd}."
                )))
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_kit::models::{Message, Role, RunEvent, SecretStore};
    use agent_kit::{ToolDef, ToolHost, ToolResult};
    use serde_json::json;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Memory(Mutex<HashMap<String, String>>);

    impl SecretStore for Memory {
        fn get(&self, account: &str) -> agent_kit::models::Result<Option<String>> {
            Ok(self.0.lock().unwrap().get(account).cloned())
        }
        fn set(&self, account: &str, value: &str) -> agent_kit::models::Result<()> {
            self.0.lock().unwrap().insert(account.into(), value.into());
            Ok(())
        }
        fn delete(&self, account: &str) -> agent_kit::models::Result<()> {
            self.0.lock().unwrap().remove(account);
            Ok(())
        }
    }

    fn library() -> (tempfile::TempDir, Library) {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::with(dir.path().to_path_buf(), Arc::new(Memory::default()));
        (dir, library)
    }

    fn preset_of(page: &Value, task: &str) -> String {
        page["tasks"][task]["preset"].as_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn models_registers_both_tasks_at_their_starting_presets() {
        let (dir, library) = library();
        assert!(dir.path().join("models/models.json").is_file());
        let page = library.ui("get", json!({})).await.unwrap();
        for (task, name, need) in [
            (ASSISTANT, "Assistant", "tools"),
            (ADD_SOURCE, "Add a source", "schema"),
        ] {
            let found = &page["tasks"][task];
            assert_eq!(found["app"], "engram");
            assert_eq!(found["name"], name);
            assert_eq!(found["starts_at"], "standard");
            assert_eq!(found["needs"], json!([need]));
            assert_eq!(preset_of(&page, task), "standard");
            assert_eq!(found["resolved"]["problem"]["kind"], "no_model");
        }
    }

    #[tokio::test]
    async fn models_says_in_plain_words_that_none_is_chosen() {
        let (_dir, library) = library();
        let err = library.available(ADD_SOURCE).unwrap_err();
        assert_eq!(err.kind, "no_model");
        assert_eq!(err.message, "No model is chosen for Add a source.");
        let request = AnswerRequest {
            messages: vec![Message {
                role: Role::User,
                content: "hi".into(),
            }],
            ..Default::default()
        };
        let err = library.answer(ASSISTANT, request).await.unwrap_err();
        assert_eq!(err.kind, "no_model");
    }

    #[tokio::test]
    async fn models_preset_can_be_added_given_to_a_task_and_deleted() {
        let (_dir, library) = library();
        let preset = |id: Option<&str>, name: &str| json!({ "id": id, "name": name, "provider": "ollama", "model": "m", "reasoning": null });
        let added = library
            .ui("save_preset", preset(None, "Careful reading"))
            .await
            .unwrap();
        let id = added["id"].as_str().unwrap();
        library
            .ui("save_preset", preset(Some(id), "Slow reading"))
            .await
            .unwrap();
        library
            .ui("set_task", json!({ "task": ADD_SOURCE, "preset": id }))
            .await
            .unwrap();
        library.available(ADD_SOURCE).unwrap();
        let page = library.ui("get", json!({})).await.unwrap();
        assert_eq!(page["tasks"][ADD_SOURCE]["resolved"]["model"], "m");
        let presets = page["presets"].as_array().unwrap();
        assert!(presets.iter().any(|p| p["name"] == "Slow reading"));

        let gone = library
            .ui("delete_preset", json!({ "id": id }))
            .await
            .unwrap();
        assert_eq!(gone["reset_tasks"], json!([ADD_SOURCE]));
        let page = library.ui("get", json!({})).await.unwrap();
        assert_eq!(preset_of(&page, ADD_SOURCE), "standard");
        assert_eq!(library.available(ADD_SOURCE).unwrap_err().kind, "no_model");

        let err = library
            .ui("delete_preset", json!({ "id": "standard" }))
            .await
            .unwrap_err();
        assert_eq!(err.kind, "config");
    }

    #[test]
    fn models_broken_shared_file_is_reported_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("models/models.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "not json").unwrap();
        let library = Library::with(dir.path().to_path_buf(), Arc::new(Memory::default()));
        let err = library.available(ASSISTANT).unwrap_err();
        assert_eq!(err.kind, "config");
        assert!(err.message.contains("models.json"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "not json");
    }

    struct Tools(Mutex<Vec<String>>);

    impl ToolHost for Tools {
        fn tools(&self) -> Vec<ToolDef> {
            Vec::new()
        }
        fn call<'a, 'b, 'c>(
            &'a self,
            name: &'b str,
            _args: Value,
        ) -> Pin<Box<dyn Future<Output = ToolResult> + Send + 'c>>
        where
            'a: 'c,
            'b: 'c,
            Self: 'c,
        {
            self.0.lock().unwrap().push(name.to_string());
            Box::pin(async { ToolResult::ok("done") })
        }
    }

    #[tokio::test]
    async fn models_scripted_run_calls_the_tools_in_order() {
        let scripted = Scripted::with(vec![Ok(Reply::Tools(
            vec![("search".into(), json!({})), ("read".into(), json!({}))],
            "Found it.".into(),
        ))]);
        let tools = Arc::new(Tools(Mutex::default()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let seen = events.clone();
        let request = RunRequest {
            system: "s".into(),
            messages: Vec::new(),
            tools: tools.clone(),
            web_search: false,
            schema: None,
            preset: None,
            limits: Default::default(),
            cancel: Default::default(),
            on_event: Some(Arc::new(move |e: RunEvent| seen.lock().unwrap().push(e))),
        };
        let outcome = scripted.run(ASSISTANT, request).await.unwrap();
        assert_eq!((outcome.text.as_str(), outcome.steps), ("Found it.", 2));
        assert_eq!(*tools.0.lock().unwrap(), ["search", "read"]);
        assert_eq!(events.lock().unwrap().len(), 5);
        assert_eq!(scripted.request(0).task, ASSISTANT);
    }
}
