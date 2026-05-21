mod cdp;
mod config;
mod injector;
mod ipc;
mod state;
mod watcher;

use anyhow::Result;
use std::collections::HashMap;
use tokio::time::{interval, Duration};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

use config::{read_config, socket_path};
use injector::{on_app_connected, on_app_disconnected};
use state::new_state;
use watcher::{PortWatcher, PortEvent};

#[tokio::main]
async fn main() -> Result<()> {
    // Init logging — respects RUST_LOG env var, defaults to info
    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(EnvFilter::from_default_env().add_directive("electroncss_daemon=info".parse()?))
        .init();

    tracing::info!("ElectronCSS daemon v{} starting", env!("CARGO_PKG_VERSION"));

    let config = read_config()?;
    tracing::info!("Loaded {} app profile(s)", config.apps.len());

    let state = new_state(config.clone());

    // Build initial port list from enabled profiles
    let ports: Vec<u16> = config
        .apps
        .iter()
        .filter(|a| a.enabled)
        .map(|a| a.debug_port)
        .collect();

    let mut watcher = PortWatcher::new(ports);

    // Map port → bundle_id for quick lookup (rebuilt each poll cycle from live config)
    let mut port_to_bundle: HashMap<u16, String> = config
        .apps
        .iter()
        .filter(|a| a.enabled)
        .map(|a| (a.debug_port, a.bundle_id.clone()))
        .collect();
    let _ = &port_to_bundle; // suppress dead-code on initial assignment

    // Start IPC server in background
    let socket = socket_path();
    let ipc_state = state.clone();
    tokio::spawn(async move {
        if let Err(e) = ipc::run_ipc_server(&socket, ipc_state).await {
            tracing::error!("IPC server error: {}", e);
        }
    });

    tracing::info!("Watching ports: {:?}", watcher.ports_snapshot());

    // Main polling loop — 2 second interval
    let mut ticker = interval(Duration::from_secs(2));

    loop {
        ticker.tick().await;

        // Re-read config to pick up any changes made via IPC
        {
            let cfg = state.config.read().await;
            let new_ports: Vec<u16> = cfg
                .apps
                .iter()
                .filter(|a| a.enabled)
                .map(|a| a.debug_port)
                .collect();

            port_to_bundle = cfg
                .apps
                .iter()
                .filter(|a| a.enabled)
                .map(|a| (a.debug_port, a.bundle_id.clone()))
                .collect();

            watcher.update_ports(new_ports);
        }

        for event in watcher.poll() {
            match event {
                PortEvent::Opened(port) => {
                    if let Some(bundle_id) = port_to_bundle.get(&port) {
                        on_app_connected(&state, bundle_id, port).await;
                    }
                }
                PortEvent::Closed(port) => {
                    if let Some(bundle_id) = port_to_bundle.get(&port) {
                        on_app_disconnected(&state, bundle_id).await;
                    }
                }
            }
        }
    }
}
