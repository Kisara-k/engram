//! The connection for agents: serves the nine functions of `agent-kit`'s `connect` on
//! 127.0.0.1 while the owner allows it, and says how a launch treats the window.

mod functions;
#[cfg(test)]
mod tests;

use crate::changes::ChangeCtx;
use crate::engine::{AppInfo, Engine};
use crate::error::Result;
use agent_kit::connect::{self, Apps, ServerHandle};
use functions::Functions;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::State;

/// Starts without showing the window, for a launch made on the user's behalf.
const BACKGROUND: &str = "--background";
/// Ends the running instance; without one, the launch itself ends at once.
const QUIT: &str = "--quit";

/// Whether a launch with these arguments shows the window: the first one by starting visible, a
/// later one by bringing the running window forward.
pub fn shows_window<S: AsRef<OsStr>>(args: impl IntoIterator<Item = S>) -> bool {
    !args.into_iter().any(|a| a.as_ref() == BACKGROUND)
}

/// Whether a launch with these arguments asks the running instance to end.
pub fn asks_to_quit<S: AsRef<OsStr>>(args: impl IntoIterator<Item = S>) -> bool {
    args.into_iter().any(|a| a.as_ref() == QUIT)
}

/// Brings Engram's window forward. A closure, so that only `lib.rs` knows the window.
pub type ShowWindow = Arc<dyn Fn() + Send + Sync>;

pub struct Link {
    engine: Engine,
    name: &'static str,
    /// The folder shared between the owner's applications, when there is one.
    shared: Option<PathBuf>,
    show: ShowWindow,
    server: tokio::sync::Mutex<Server>,
    failure: Mutex<Option<String>>,
}

#[derive(Default)]
struct Server {
    handle: Option<ServerHandle>,
    /// Set when the app exits, so that nothing starts again.
    closed: bool,
}

impl Link {
    pub fn new(
        engine: Engine,
        identifier: &str,
        shared: Option<PathBuf>,
        show: ShowWindow,
    ) -> Link {
        Link {
            engine,
            name: if identifier.ends_with(".dev") {
                "engram.dev"
            } else {
                "engram"
            },
            shared,
            show,
            server: tokio::sync::Mutex::default(),
            failure: Mutex::default(),
        }
    }

    /// Starts or stops serving so that it matches the setting. A failure is kept for the Settings
    /// page and tried again at the next call; the app works without the connection.
    pub async fn sync(&self) {
        let mut server = self.server.lock().await;
        if server.closed {
            return;
        }
        let allowed = self.engine.settings().map(|s| s.franziska_access);
        let outcome = match allowed {
            Ok(true) if server.handle.is_none() => {
                self.serve().await.map(|h| server.handle = Some(h))
            }
            Ok(true) => Ok(()),
            // Unreadable settings may hold a "no".
            Ok(false) | Err(_) => {
                if let Some(handle) = server.handle.take() {
                    handle.stop().await;
                }
                self.unregister();
                allowed.map(|_| ()).map_err(|e| e.message)
            }
        };
        if let Err(message) = &outcome {
            eprintln!("The connection for agents did not start: {message}");
        }
        *self.failure.lock().unwrap() = outcome.err();
    }

    async fn serve(&self) -> std::result::Result<ServerHandle, String> {
        let apps = self
            .shared
            .clone()
            .map(Apps::at)
            .ok_or_else(|| connect::Error::NotFound("The shared folder".into()).to_string())?;
        let functions = Arc::new(Functions::new(self.engine.clone(), self.show.clone()));
        apps.serve(self.name, "Engram", env!("CARGO_PKG_VERSION"), functions)
            .await
            .map_err(|e| e.to_string())
    }

    /// Removes the registration (`<shared>/apps/<name>.json`, as the library documents it). A
    /// stopped server leaves it behind so that a closed Engram can be started; with the switch off
    /// A connected agent must find nothing, or it would try to start an Engram that will not answer it.
    fn unregister(&self) {
        if let Some(shared) = &self.shared {
            let _ = std::fs::remove_file(shared.join("apps").join(format!("{}.json", self.name)));
        }
    }

    /// Stops serving for good, clearing the registration.
    pub async fn close(&self) {
        let mut server = self.server.lock().await;
        server.closed = true;
        if let Some(handle) = server.handle.take() {
            handle.stop().await;
        }
    }

    /// Why the connection is not running although it is allowed.
    pub fn failure(&self) -> Option<String> {
        self.failure.lock().unwrap().clone()
    }
}

/// Why a connected agent cannot reach Engram although it is allowed to; `None` when all is well.
#[tauri::command]
pub async fn franziska_status(link: State<'_, Arc<Link>>) -> Result<Option<String>> {
    link.sync().await;
    Ok(link.failure())
}

#[tauri::command]
pub async fn franziska_access_set(
    engine: State<'_, Engine>,
    link: State<'_, Arc<Link>>,
    allowed: bool,
) -> Result<AppInfo> {
    engine.franziska_access_set(&ChangeCtx::user("Change settings"), allowed)?;
    link.sync().await;
    engine.app_info()
}
