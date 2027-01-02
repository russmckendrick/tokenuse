use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, MutexGuard, OnceLock,
};

use serde::Serialize;
use tauri::{Manager, Runtime, State};
use thiserror::Error;
use tokenuse::app::App;

pub(crate) type SharedState = Arc<DesktopState>;
pub(crate) type CommandResult<T> = Result<T, CommandError>;

#[derive(Default)]
pub(crate) struct DesktopState {
    // Only blocking workers wait for startup. Close and quit must always be
    // possible, even before the archive is available or while a query runs.
    pub(crate) app: OnceLock<Result<Mutex<App>, String>>,
    quitting: AtomicBool,
    // The saved Dock preference, readable on the UI thread without waiting
    // for the app lock.
    #[cfg(target_os = "macos")]
    dock_hidden: AtomicBool,
}

impl DesktopState {
    pub(crate) fn lock_app(&self) -> CommandResult<MutexGuard<'_, App>> {
        self.app
            .wait()
            .as_ref()
            .map_err(|e| CommandError::Tokenuse(e.clone()))?
            .lock()
            .map_err(|_| CommandError::StatePoisoned)
    }

    pub(crate) fn quitting(&self) -> bool {
        self.quitting.load(Ordering::Relaxed)
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn set_dock_hidden(&self, hidden: bool) {
        self.dock_hidden.store(hidden, Ordering::Relaxed);
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn dock_hidden(&self) -> bool {
        self.dock_hidden.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Error)]
pub(crate) enum CommandError {
    #[error("desktop state is unavailable")]
    StatePoisoned,
    #[error("background task failed: {0}")]
    Join(String),
    #[error("unknown {kind}: {value}")]
    Unknown { kind: &'static str, value: String },
    #[error("{0}")]
    Tokenuse(String),
}

impl Serialize for CommandError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::ser::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub(crate) async fn with_app<T, F>(state: State<'_, SharedState>, f: F) -> CommandResult<T>
where
    T: Send + 'static,
    F: FnOnce(&mut App) -> CommandResult<T> + Send + 'static,
{
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut app = state.lock_app()?;
        app.poll_reload();
        tokenuse::ingest::with_project_roots(|| f(&mut app))
    })
    .await
    .map_err(|e| CommandError::Join(e.to_string()))?
}

pub(crate) fn save_user_settings(app: &App) -> CommandResult<()> {
    app.settings
        .save(&app.paths)
        .map_err(|e| CommandError::Tokenuse(e.to_string()))
}

pub(crate) fn unknown(kind: &'static str, value: &str) -> CommandError {
    CommandError::Unknown {
        kind,
        value: value.into(),
    }
}

pub(crate) fn mark_quitting<R: Runtime>(app_handle: &tauri::AppHandle<R>) {
    let state = app_handle.state::<SharedState>();
    state.quitting.store(true, Ordering::Relaxed);
    // Join the listener's threads before exit instead of aborting them
    // mid-request; the process teardown would close the socket anyway.
    crate::mcp_http::stop();
}

pub(crate) fn is_quitting<R: Runtime>(app_handle: &tauri::AppHandle<R>) -> bool {
    let state = app_handle.state::<SharedState>();
    state.quitting()
}
