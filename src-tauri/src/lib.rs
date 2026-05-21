pub mod argv_configurator;
pub mod commands;
pub mod daemon_installer;
pub mod ipc_client;

use commands::*;
use tauri::{
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, WebviewUrl, WebviewWindowBuilder,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_positioner::init())
        .setup(|app| {
            // Hide from Dock on macOS (accessory app)
            #[cfg(target_os = "macos")]
            {
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            }

            // Create the invisible popover window up-front
            let popover = WebviewWindowBuilder::new(
                app,
                "popover",
                WebviewUrl::App("index.html?window=popover".into()),
            )
            .title("ElectronCSS")
            .inner_size(280.0, 400.0)
            .resizable(false)
            .decorations(false)
            .always_on_top(true)
            .visible(false)
            .skip_taskbar(true)
            .build()?;

            // Embed tray icon at compile time — monochrome gem outline template
            // icon_as_template(true) lets macOS invert it for light/dark menu bar
            let tray_icon = tauri::image::Image::from_bytes(
                include_bytes!("../icons/tray.png")
            ).expect("tray icon load failed");

            let _tray = TrayIconBuilder::new()
                .icon(tray_icon)
                .icon_as_template(true)
                .tooltip("ElectronCSS")
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(win) = app.get_webview_window("popover") {
                            if win.is_visible().unwrap_or(false) {
                                let _ = win.hide();
                            } else {
                                // Position near tray icon using positioner plugin
                                use tauri_plugin_positioner::{Position, WindowExt};
                                let _ = win.move_window(Position::TrayCenter);
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                        }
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
