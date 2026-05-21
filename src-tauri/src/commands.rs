use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::{
    argv_configurator::{configure_argv_json as do_configure_argv, detect_argv_path},
    daemon_installer::{
        install_daemon as do_install, is_daemon_installed, start_daemon_process,
        uninstall_daemon as do_uninstall,
    },
    ipc_client::{command, send_command},
};

// ── Daemon management ────────────────────────────────────────────────────────

#[tauri::command]
pub async fn install_daemon() -> Result<(), String> {
    do_install().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn uninstall_daemon() -> Result<(), String> {
    do_uninstall().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn daemon_installed() -> bool {
    is_daemon_installed()
}

#[tauri::command]
pub async fn start_daemon() -> Result<(), String> {
    start_daemon_process().map_err(|e| e.to_string())
}

// ── Daemon IPC ───────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn get_daemon_status() -> Result<Value, String> {
    command::<Value>(&json!({"cmd": "get_status"}).to_string())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_profiles() -> Result<Value, String> {
    command::<Value>(&json!({"cmd": "list_profiles"}).to_string())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_enabled(bundle_id: String, enabled: bool) -> Result<(), String> {
    let req = json!({"cmd": "set_enabled", "bundle_id": bundle_id, "enabled": enabled});
    send_command(&req.to_string())
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn reload_css(bundle_id: String) -> Result<(), String> {
    let req = json!({"cmd": "reload_css", "bundle_id": bundle_id});
    send_command(&req.to_string())
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_css(bundle_id: String, css: String) -> Result<(), String> {
    let req = json!({"cmd": "save_css", "bundle_id": bundle_id, "css": css});
    send_command(&req.to_string())
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_css(bundle_id: String) -> Result<String, String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let path = std::path::PathBuf::from(&home)
        .join(".config")
        .join("electroncss")
        .join(&bundle_id)
        .join("custom.css");
    if path.exists() {
        std::fs::read_to_string(&path).map_err(|e| e.to_string())
    } else {
        Ok(format!("/* ElectronCSS — {} */\n", bundle_id))
    }
}

#[tauri::command]
pub async fn add_profile(profile: Value) -> Result<(), String> {
    let req = json!({"cmd": "add_profile", "profile": profile});
    send_command(&req.to_string())
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remove_profile(bundle_id: String) -> Result<(), String> {
    let req = json!({"cmd": "remove_profile", "bundle_id": bundle_id});
    send_command(&req.to_string())
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

// ── argv.json configuration ──────────────────────────────────────────────────

#[tauri::command]
pub async fn configure_argv_json(
    bundle_id: String,
    port: u16,
    argv_path: String,
) -> Result<(), String> {
    do_configure_argv(&argv_path, port).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn detect_argv(bundle_id: String) -> String {
    detect_argv_path(&bundle_id)
}

// ── Window management ────────────────────────────────────────────────────────

#[tauri::command]
pub async fn open_settings_window(app: AppHandle) -> Result<(), String> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};

    if let Some(win) = app.get_webview_window("settings") {
        win.show().map_err(|e: tauri::Error| e.to_string())?;
        win.set_focus().map_err(|e: tauri::Error| e.to_string())?;
        return Ok(());
    }

    WebviewWindowBuilder::new(&app, "settings", WebviewUrl::App("index.html?window=settings".into()))
        .title("ElectronCSS")
        .inner_size(900.0, 620.0)
        .min_inner_size(700.0, 500.0)
        .center()
        .build()
        .map_err(|e| e.to_string())?;

    Ok(())
}
