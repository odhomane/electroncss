pub mod argv_configurator;
pub mod commands;
pub mod daemon_installer;
pub mod ipc_client;

use commands::*;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use tauri::{
    menu::{Menu, MenuBuilder, MenuItemBuilder, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, WebviewUrl, WebviewWindowBuilder,
};

// ── Daemon query (blocking, fast < 1ms) ──────────────────────────────────────

struct AppInfo {
    name: String,
    status: String,
    enabled: bool,
}

fn query_profiles_sync() -> Vec<AppInfo> {
    let home = std::env::var("HOME").unwrap_or_default();
    let socket_path = format!("{}/.config/electroncss/daemon.sock", home);
    let Ok(mut stream) = UnixStream::connect(&socket_path) else { return vec![] };
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(400)));
    let _ = stream.write_all(b"{\"cmd\":\"list_profiles\"}\n");
    let mut line = String::new();
    let _ = BufReader::new(&mut stream).read_line(&mut line);
    let v: serde_json::Value = serde_json::from_str(line.trim()).unwrap_or_default();
    v["data"].as_array().map(|arr| arr.iter().map(|p| AppInfo {
        name:    p["name"].as_str().unwrap_or("Unknown").to_string(),
        status:  p["status"].as_str().unwrap_or("waiting").to_string(),
        enabled: p["enabled"].as_bool().unwrap_or(true),
    }).collect()).unwrap_or_default()
}

fn status_dot(status: &str, enabled: bool) -> &'static str {
    if !enabled { return "○" }
    match status { "connected" => "●", "error" => "✕", _ => "◌" }
}

// ── Context menu ─────────────────────────────────────────────────────────────

fn build_context_menu(app: &tauri::AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let profiles = query_profiles_sync();
    let mut b = MenuBuilder::new(app);

    if profiles.is_empty() {
        b = b.item(&MenuItemBuilder::new("No apps configured").enabled(false).build(app)?);
    } else {
        b = b.item(&MenuItemBuilder::new("Targeting").enabled(false).build(app)?);
        for p in &profiles {
            let label = format!("    {}  {}", status_dot(&p.status, p.enabled), p.name);
            b = b.item(&MenuItemBuilder::new(label).enabled(false).build(app)?);
        }
    }

    b = b
        .item(&PredefinedMenuItem::separator(app)?)
        .item(&MenuItemBuilder::new("Open Settings").id("open_settings").build(app)?)
        .item(&PredefinedMenuItem::separator(app)?)
        .item(&MenuItemBuilder::new("Quit ElectronCSS").id("quit").build(app)?);

    b.build()
}

// ── App entry point ───────────────────────────────────────────────────────────

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_positioner::init())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // Pre-create the invisible popover window
            let _popover = WebviewWindowBuilder::new(
                app, "popover",
                WebviewUrl::App("index.html?window=popover".into()),
            )
            .title("ElectronCSS")
            .inner_size(280.0, 420.0)
            .resizable(false)
            .decorations(false)
            .always_on_top(true)
            .visible_on_all_workspaces(true)
            .visible(false)
            .skip_taskbar(true)
            .build()?;

            // Build initial context menu (attached to tray — macOS shows on right-click)
            let initial_menu = build_context_menu(app.app_handle())?;

            let tray_icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))
                .expect("tray icon load failed");

            TrayIconBuilder::with_id("main")
                .icon(tray_icon)
                .icon_as_template(true)
                .tooltip("ElectronCSS")
                .menu(&initial_menu)
                .show_menu_on_left_click(false)      // left click = popover, not menu
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open_settings" => {
                        tauri::async_runtime::spawn({
                            let h = app.clone();
                            async move { let _ = open_settings_window(h).await; }
                        });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray: &tauri::tray::TrayIcon<tauri::Wry>, event: TrayIconEvent| {
                    match event {
                        // Left click → toggle popover
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up, ..
                        } => {
                            let app = tray.app_handle();
                            if let Some(win) = app.get_webview_window("popover") {
                                if win.is_visible().unwrap_or(false) {
                                    let _ = win.hide();
                                } else {
                                    use tauri_plugin_positioner::{Position, WindowExt};
                                    let _ = win.move_window(Position::TrayCenter);
                                    let _ = win.show();
                                    let _ = win.set_focus();
                                }
                            }
                        }

                        // Right click → refresh menu with latest status before macOS shows it
                        TrayIconEvent::Click {
                            button: MouseButton::Right,
                            button_state: MouseButtonState::Down, ..
                        } => {
                            let app = tray.app_handle();
                            if let Ok(fresh_menu) = build_context_menu(app) {
                                let _ = tray.set_menu(Some(fresh_menu));
                            }
                        }

                        _ => {}
                    }
                })
                .build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            install_daemon,
            uninstall_daemon,
            daemon_installed,
            start_daemon,
            get_daemon_status,
            list_profiles,
            set_enabled,
            reload_css,
            save_css,
            get_css,
            add_profile,
            remove_profile,
            configure_argv_json,
            detect_argv,
            open_settings_window,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ElectronCSS");
}
