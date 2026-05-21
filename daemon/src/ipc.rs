use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

use crate::config::{self, AppProfile};
use crate::state::State;

// ── Wire protocol ────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum IpcRequest {
    Ping,
    GetStatus,
    ListProfiles,
    SetEnabled {
        bundle_id: String,
        enabled: bool,
    },
    ReloadCss {
        bundle_id: String,
    },
    AddProfile {
        profile: AppProfile,
    },
    RemoveProfile {
        bundle_id: String,
    },
    SaveCss {
        bundle_id: String,
        css: String,
    },
}

#[derive(Debug, Serialize)]
pub struct IpcResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl IpcResponse {
    pub fn ok(data: serde_json::Value) -> Self {
        Self { ok: true, data: Some(data), error: None }
    }
    pub fn ok_empty() -> Self {
        Self { ok: true, data: None, error: None }
    }
    pub fn err(msg: impl Into<String>) -> Self {
        Self { ok: false, data: None, error: Some(msg.into()) }
    }
}

// ── Server ───────────────────────────────────────────────────────────────────

pub async fn run_ipc_server(socket_path: &Path, state: State) -> Result<()> {
    // Remove stale socket file if it exists
    if socket_path.exists() {
        std::fs::remove_file(socket_path)?;
    }
    // Ensure parent dir exists
    std::fs::create_dir_all(socket_path.parent().unwrap())?;

    let listener = UnixListener::bind(socket_path)?;
    tracing::info!("IPC server listening on {:?}", socket_path);

    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                let state = state.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle_connection(stream, state).await {
                        tracing::warn!("IPC connection error: {}", e);
                    }
                });
            }
            Err(e) => {
                tracing::error!("IPC accept error: {}", e);
            }
        }
    }
}

async fn handle_connection(stream: UnixStream, state: State) -> Result<()> {
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();

    loop {
        line.clear();
        let n = reader.read_line(&mut line).await?;
        if n == 0 {
            break; // client disconnected
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<IpcRequest>(trimmed) {
            Ok(req) => dispatch(req, &state).await,
            Err(e) => IpcResponse::err(format!("Parse error: {}", e)),
        };

        let mut json = serde_json::to_string(&response)?;
        json.push('\n');
        write_half.write_all(json.as_bytes()).await?;
    }

    Ok(())
}

async fn dispatch(req: IpcRequest, state: &State) -> IpcResponse {
    match req {
        IpcRequest::Ping => IpcResponse::ok(serde_json::json!("pong")),

        IpcRequest::GetStatus => {
            IpcResponse::ok(serde_json::json!({
                "version": env!("CARGO_PKG_VERSION"),
                "pid": std::process::id(),
            }))
        }

        IpcRequest::ListProfiles => {
            let config = state.config.read().await;
            let runtimes = state.runtimes.lock().await;
            let profiles: Vec<serde_json::Value> = config
                .apps
                .iter()
                .map(|app| {
                    let status = runtimes
                        .get(&app.bundle_id)
                        .map(|r| r.status.to_string())
                        .unwrap_or_else(|| {
                            if app.enabled {
                                "waiting".to_string()
                            } else {
                                "disabled".to_string()
                            }
                        });
                    serde_json::json!({
                        "bundle_id": app.bundle_id,
                        "name": app.name,
                        "debug_port": app.debug_port,
                        "enabled": app.enabled,
                        "status": status,
                    })
                })
                .collect();
            IpcResponse::ok(serde_json::json!(profiles))
        }

        IpcRequest::SetEnabled { bundle_id, enabled } => {
            let mut config = state.config.write().await;
            if let Some(app) = config.apps.iter_mut().find(|a| a.bundle_id == bundle_id) {
                app.enabled = enabled;
                drop(config); // release write lock before disk I/O
                let config = state.config.read().await;
                if let Err(e) = crate::config::write_config(&config) {
                    return IpcResponse::err(format!("Config write failed: {}", e));
                }
                IpcResponse::ok_empty()
            } else {
                IpcResponse::err(format!("App not found: {}", bundle_id))
            }
        }

        IpcRequest::ReloadCss { bundle_id } => {
            let css = match config::read_css(&bundle_id) {
                Ok(c) => c,
                Err(e) => return IpcResponse::err(format!("CSS read failed: {}", e)),
            };
            let runtimes = state.runtimes.lock().await;
            if let Some(runtime) = runtimes.get(&bundle_id) {
                let _ = runtime.css_sender.send(css);
                IpcResponse::ok_empty()
            } else {
                IpcResponse::err(format!("App not connected: {}", bundle_id))
            }
        }

        IpcRequest::AddProfile { profile } => {
            let mut config = state.config.write().await;
            if config.apps.iter().any(|a| a.bundle_id == profile.bundle_id) {
                return IpcResponse::err("Profile already exists");
            }
            let bundle_id = profile.bundle_id.clone();
            config.apps.push(profile);
            if let Err(e) = crate::config::write_config(&config) {
                return IpcResponse::err(format!("Config write failed: {}", e));
            }
            // Create starter CSS file
            let _ = config::ensure_css_file(&bundle_id);
            IpcResponse::ok_empty()
        }

        IpcRequest::RemoveProfile { bundle_id } => {
            let mut config = state.config.write().await;
            let before = config.apps.len();
            config.apps.retain(|a| a.bundle_id != bundle_id);
            if config.apps.len() == before {
                return IpcResponse::err(format!("App not found: {}", bundle_id));
            }
            if let Err(e) = crate::config::write_config(&config) {
                return IpcResponse::err(format!("Config write failed: {}", e));
            }
            IpcResponse::ok_empty()
        }

        IpcRequest::SaveCss { bundle_id, css } => {
            let path = config::css_path(&bundle_id);
            if let Err(e) = std::fs::create_dir_all(path.parent().unwrap()) {
                return IpcResponse::err(format!("Dir create failed: {}", e));
            }
            if let Err(e) = std::fs::write(&path, &css) {
                return IpcResponse::err(format!("CSS write failed: {}", e));
            }
            // Also push to live watch channel if connected
            let runtimes = state.runtimes.lock().await;
            if let Some(runtime) = runtimes.get(&bundle_id) {
                let _ = runtime.css_sender.send(css);
            }
            IpcResponse::ok_empty()
        }
    }
}

// ── Client helper (used by Tauri app) ────────────────────────────────────────

pub async fn send_ipc_command(socket_path: &Path, request: &str) -> Result<String> {
    let mut stream = UnixStream::connect(socket_path).await?;
    let mut line = request.to_string();
    if !line.ends_with('\n') {
        line.push('\n');
    }
    stream.write_all(line.as_bytes()).await?;
    stream.flush().await?;

    let mut reader = BufReader::new(&mut stream);
    let mut response = String::new();
    reader.read_line(&mut response).await?;
    Ok(response)
}
