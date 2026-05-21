use anyhow::{Context, Result};
use serde_json::Value;
use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

pub fn socket_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home)
        .join(".config")
        .join("electroncss")
        .join("daemon.sock")
}

/// Send a JSON command to the daemon and return the parsed response.
pub async fn send_command(json: &str) -> Result<Value> {
    let path = socket_path();
    let mut stream = UnixStream::connect(&path)
        .await
        .context("Cannot connect to daemon socket — is the daemon running?")?;

    let mut line = json.to_string();
    if !line.ends_with('\n') {
        line.push('\n');
    }
    stream.write_all(line.as_bytes()).await?;
    stream.flush().await?;

    let mut reader = BufReader::new(&mut stream);
    let mut response = String::new();
    reader.read_line(&mut response).await?;

    serde_json::from_str(&response).context("Failed to parse daemon response")
}

/// Convenience: send a command and return the `data` field as T.
pub async fn command<T: serde::de::DeserializeOwned>(json: &str) -> Result<T> {
    let resp = send_command(json).await?;
    if resp["ok"].as_bool() == Some(false) {
        let err = resp["error"].as_str().unwrap_or("Unknown daemon error");
        anyhow::bail!("{}", err);
    }
    serde_json::from_value(resp["data"].clone()).context("Failed to deserialize response data")
}
