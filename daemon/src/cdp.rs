use anyhow::{Context, Result};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use tokio_tungstenite::{connect_async, tungstenite::Message};

static MSG_ID: AtomicU64 = AtomicU64::new(10);

fn next_id() -> u64 {
    MSG_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Deserialize, Clone)]
pub struct CdpTarget {
    pub id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub target_type: String,
    #[serde(rename = "webSocketDebuggerUrl", default)]
    pub ws_url: Option<String>,
}

/// Fetch all available CDP targets from the debug port.
pub async fn list_targets(port: u16) -> Result<Vec<CdpTarget>> {
    let url = format!("http://localhost:{}/json", port);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .build()?;
    let targets = client
        .get(&url)
        .send()
        .await
        .context("Failed to connect to CDP endpoint")?
        .json::<Vec<CdpTarget>>()
        .await
        .context("Failed to parse CDP targets")?;
    Ok(targets)
}

/// Build the idempotent CSS injection JS snippet.
pub fn build_inject_js(bundle_id: &str, css: &str) -> String {
    // Escape backticks and backslashes so the CSS is safe inside a JS template literal
    let escaped = css
        .replace('\\', "\\\\")
        .replace('`', "\\`")
        .replace('$', "\\$");
    format!(
        r#"(function() {{
  var id = 'electroncss-{}';
  var el = document.getElementById(id);
  if (!el) {{
    el = document.createElement('style');
    el.id = id;
    (document.head || document.documentElement).appendChild(el);
  }}
  el.textContent = `{}`;
}})()"#,
        bundle_id, escaped
    )
}

/// Open a persistent CDP WebSocket session for one renderer target.
/// Injects CSS immediately, re-injects on Page.loadEventFired, and
/// watches the css_rx channel for live CSS updates.
///
/// Returns when the WebSocket closes (target gone / app quit).
pub async fn run_injection_session(
    ws_url: String,
    bundle_id: String,
    initial_css: String,
    mut css_rx: tokio::sync::watch::Receiver<String>,
    cancel: tokio_util::sync::CancellationToken,
) -> Result<()> {
    let (ws_stream, _) = connect_async(&ws_url)
        .await
        .with_context(|| format!("WebSocket connect failed: {}", ws_url))?;
    let (mut write, mut read) = ws_stream.split();

    tracing::info!("CDP connected: {} ({})", bundle_id, ws_url);

    // Enable Page domain events so we get loadEventFired
    let enable = json!({"id": next_id(), "method": "Page.enable", "params": {}});
    write
        .send(Message::Text(enable.to_string()))
        .await
        .context("Page.enable send failed")?;

    // Initial injection
    let inject_js = build_inject_js(&bundle_id, &initial_css);
    let eval = json!({"id": next_id(), "method": "Runtime.evaluate", "params": {"expression": inject_js, "returnByValue": false}});
    write
        .send(Message::Text(eval.to_string()))
        .await
        .context("Initial evaluate failed")?;

    let mut current_css = initial_css;

    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                tracing::info!("Injection session cancelled for {}", bundle_id);
                break;
            }

            msg = read.next() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(v) = serde_json::from_str::<Value>(&text) {
                            let method = v["method"].as_str().unwrap_or("");
                            if method == "Page.loadEventFired" {
                                tracing::debug!("Page reloaded, re-injecting CSS for {}", bundle_id);
                                let js = build_inject_js(&bundle_id, &current_css);
                                let eval = json!({"id": next_id(), "method": "Runtime.evaluate", "params": {"expression": js, "returnByValue": false}});
                                if write.send(Message::Text(eval.to_string())).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => {
                        tracing::info!("CDP WebSocket closed for {}", bundle_id);
                        break;
                    }
                    Some(Err(e)) => {
                        tracing::warn!("CDP WebSocket error for {}: {}", bundle_id, e);
                        break;
                    }
                    _ => {}
                }
            }

            // CSS file changed — live reload
            Ok(()) = css_rx.changed() => {
                let new_css = css_rx.borrow().clone();
                if new_css != current_css {
                    current_css = new_css;
                    tracing::info!("CSS updated, re-injecting for {}", bundle_id);
                    let js = build_inject_js(&bundle_id, &current_css);
                    let eval = json!({"id": next_id(), "method": "Runtime.evaluate", "params": {"expression": js, "returnByValue": false}});
                    if write.send(Message::Text(eval.to_string())).await.is_err() {
                        break;
                    }
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_inject_js_basic() {
        let js = build_inject_js("com.example.app", "body { color: red; }");
        assert!(js.contains("electroncss-com.example.app"));
        assert!(js.contains("body { color: red; }"));
        assert!(js.contains("getElementById"));
        assert!(js.contains("createElement"));
    }

    #[test]
    fn test_build_inject_js_escapes_backticks() {
        let css = "content: `hello`";
        let js = build_inject_js("test", css);
        assert!(js.contains("content: \\`hello\\`"));
        assert!(!js.contains("content: `hello`"));
    }

    #[test]
    fn test_build_inject_js_escapes_dollar() {
        let css = "content: '${foo}'";
        let js = build_inject_js("test", css);
        assert!(js.contains("\\${foo}"));
    }

    #[test]
    fn test_build_inject_js_idempotent_structure() {
        let js = build_inject_js("com.app", "* { box-sizing: border-box; }");
        // Should use getElementById to check for existing element
        assert!(js.contains("getElementById"));
        // Should set textContent (not innerHTML) to update safely
        assert!(js.contains("textContent"));
    }
}
