use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{watch, Mutex, RwLock};

use crate::config::Config;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum AppStatus {
    Waiting,
    Connected,
    Error,
    Disabled,
}

impl std::fmt::Display for AppStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppStatus::Waiting => write!(f, "waiting"),
            AppStatus::Connected => write!(f, "connected"),
            AppStatus::Error => write!(f, "error"),
            AppStatus::Disabled => write!(f, "disabled"),
        }
    }
}

/// Per-app runtime state: connection status + CSS watch channel.
pub struct AppRuntime {
    pub status: AppStatus,
    /// Send a new CSS string here to live-reload injection in all sessions.
    pub css_sender: watch::Sender<String>,
    /// CancellationTokens for active injection tasks — cancelled on app close.
    pub cancel_tokens: Vec<tokio_util::sync::CancellationToken>,
}

pub struct SharedState {
    pub config: RwLock<Config>,
    pub runtimes: Mutex<HashMap<String, AppRuntime>>,
}

pub type State = Arc<SharedState>;

pub fn new_state(config: Config) -> State {
    Arc::new(SharedState {
        config: RwLock::new(config),
        runtimes: Mutex::new(HashMap::new()),
    })
}
