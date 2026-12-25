//! Shared state and the errors handed to the user interface.

use alternet_core::{AlterNetError, Client, Config, Privacy, identity};
use serde::Serialize;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard, RwLock};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Default)]
pub struct State {
    client: RwLock<Option<Client>>,
    status: Mutex<AppState>,
    /// Whether scripts of sites may run.
    pub scripts: AtomicBool,
    /// `alter://` link waiting to be opened. Only the last one is kept.
    pub pending_link: Mutex<Option<String>>,
    starting: tokio::sync::Mutex<()>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Starting,
    Locked,
    Ready,
    Failed,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub phase: Phase,
    pub error: Option<String>,
    pub address: Option<String>,
    pub privacy: Privacy,
    pub identity_encrypted: bool,
    pub version: &'static str,
}

#[derive(Debug, Serialize)]
pub struct UiError {
    code: &'static str,
    message: String,
}

impl UiError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl From<AlterNetError> for UiError {
    fn from(e: AlterNetError) -> Self {
        let code = match &e {
            AlterNetError::NotFound(_) | AlterNetError::BlockNotFound(_) => "not_found",
            AlterNetError::UnknownName(_) => "unknown_name",
            AlterNetError::PassphraseRequired => "passphrase_required",
            AlterNetError::Crypto(_) => "wrong_passphrase",
            AlterNetError::QuotaExceeded { .. } => "quota",
            AlterNetError::Network(_) => "network",
            AlterNetError::InvalidAddress(_)
            | AlterNetError::InvalidInput(_)
            | AlterNetError::Config(_) => "invalid",
            AlterNetError::App(_) => "app",
            _ => "io",
        };
        Self::new(code, e.to_string())
    }
}

pub type UiResult<T> = std::result::Result<T, UiError>;

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl State {
    pub fn client(&self) -> UiResult<Client> {
        self.client
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
            .ok_or_else(|| UiError::new("not_ready", "AlterNet is still starting"))
    }

    pub fn status(&self) -> AppState {
        lock(&self.status).clone()
    }

    fn set_status(&self, app: &AppHandle, status: AppState) -> AppState {
        *lock(&self.status) = status.clone();
        let _ = app.emit("app-state", &status);
        status
    }
}

/// Opens the data directory and connects. Without a password a protected
/// identity leads to the phase `locked`.
pub async fn start(app: &AppHandle, password: Option<String>) -> UiResult<AppState> {
    let state = app.state::<State>();
    let _one_at_a_time = state.starting.lock().await;
    if state.status().phase == Phase::Ready {
        return Ok(state.status());
    }
    let mut status = AppState {
        version: env!("CARGO_PKG_VERSION"),
        ..AppState::default()
    };
    let config = match Config::load(None, None) {
        Ok(config) => config,
        Err(e) => {
            status.phase = Phase::Failed;
            status.error = Some(e.to_string());
            return Ok(state.set_status(app, status));
        }
    };
    status.privacy = config.privacy;
    let path = config.identity_path();
    status.identity_encrypted = path.exists() && identity::is_encrypted(&path).unwrap_or(false);
    if status.identity_encrypted && password.is_none() {
        status.phase = Phase::Locked;
        return Ok(state.set_status(app, status));
    }
    state.set_status(app, status.clone());

    let opened =
        tauri::async_runtime::spawn_blocking(move || Client::open(config, password.as_deref()))
            .await
            .map_err(|e| UiError::new("io", e.to_string()))?;
    let client = match opened {
        Ok(client) => client,
        Err(e @ AlterNetError::Crypto(_)) => {
            status.phase = Phase::Locked;
            state.set_status(app, status);
            return Err(e.into());
        }
        Err(e) => {
            status.phase = Phase::Failed;
            status.error = Some(e.to_string());
            return Ok(state.set_status(app, status));
        }
    };
    status.address = Some(client.author().host());
    if let Err(e) = client.go_online().await {
        // Not going online any other way: in Tor mode that would defeat its purpose.
        status.phase = Phase::Failed;
        status.error = Some(e.to_string());
        return Ok(state.set_status(app, status));
    }
    *state
        .client
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(client);
    status.phase = Phase::Ready;
    Ok(state.set_status(app, status))
}
