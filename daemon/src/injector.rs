use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use crate::{
    cdp::{list_targets, run_injection_session},
    config,
    state::{AppRuntime, AppStatus, State},
};

/// Called when we detect that a configured app's debug port has opened.
/// Fetches targets, spawns an injection session per renderer target.
pub async fn on_app_connected(state: &State, bundle_id: &str, port: u16) {
    tracing::info!("App connected: {} on port {}", bundle_id, port);

    let css = config::read_css(bundle_id).unwrap_or_default();
    let (css_tx, css_rx) = watch::channel(css.clone());

    let targets = match list_targets(port).await {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!("Failed to list CDP targets for {}: {}", bundle_id, e);
            let mut runtimes = state.runtimes.lock().await;
            runtimes.insert(
                bundle_id.to_string(),
                AppRuntime {
                    status: AppStatus::Error,
                    css_sender: css_tx,
                    cancel_tokens: vec![],
                },
            );
            return;
        }
    };

    let mut cancel_tokens = vec![];

    for target in targets {
        let ws_url = match &target.ws_url {
            Some(u) => u.clone(),
            None => continue, // no debugger URL — skip
        };

        // Only inject into page targets (skip worker, service worker, etc.)
        if target.target_type != "page" {
            continue;
        }

        let cancel = CancellationToken::new();
        cancel_tokens.push(cancel.clone());

        let bundle_id_owned = bundle_id.to_string();
        let css_rx_clone = css_rx.clone();
        let css_clone = css.clone();
        let state_clone = state.clone();
        let bid_for_status = bundle_id.to_string();

        tokio::spawn(async move {
            let result = run_injection_session(
                ws_url,
                bundle_id_owned.clone(),
                css_clone,
                css_rx_clone,
                cancel,
            )
            .await;

            if let Err(e) = result {
                tracing::warn!("Injection session ended with error: {}", e);
            }

            // When a session ends, update status back to waiting
            // (the app may have just opened a new window — watcher will re-connect)
            let mut runtimes = state_clone.runtimes.lock().await;
            if let Some(r) = runtimes.get_mut(&bid_for_status) {
                // Only downgrade if we're not already in error state
                if r.status == AppStatus::Connected {
                    r.status = AppStatus::Waiting;
                }
            }
        });
    }

    let mut runtimes = state.runtimes.lock().await;
    runtimes.insert(
        bundle_id.to_string(),
        AppRuntime {
            status: if cancel_tokens.is_empty() {
                AppStatus::Waiting
            } else {
                AppStatus::Connected
            },
            css_sender: css_tx,
            cancel_tokens,
        },
    );
}

/// Called when the debug port closes (app quit).
pub async fn on_app_disconnected(state: &State, bundle_id: &str) {
    tracing::info!("App disconnected: {}", bundle_id);
    let mut runtimes = state.runtimes.lock().await;
    if let Some(runtime) = runtimes.get_mut(bundle_id) {
        // Cancel all active injection tasks
        for token in &runtime.cancel_tokens {
            token.cancel();
        }
        runtime.cancel_tokens.clear();
        runtime.status = AppStatus::Waiting;
    }
}
