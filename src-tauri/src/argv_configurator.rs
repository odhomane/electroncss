use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// Expand `~` to the user's home directory.
pub fn expand_path(path: &str) -> PathBuf {
    if path.starts_with("~/") {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        PathBuf::from(home).join(&path[2..])
    } else {
        PathBuf::from(path)
    }
}

/// Read argv.json at the given path, merge in the debug port, write back.
/// Creates the file and parent directory if they don't exist.
pub fn configure_argv_json(argv_path: &str, debug_port: u16) -> Result<()> {
    let path = expand_path(argv_path);

    // Ensure parent directory exists
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create directory: {}", parent.display()))?;
    }

    // Read existing JSON or start fresh
    let mut obj: serde_json::Map<String, serde_json::Value> = if path.exists() {
        let content = std::fs::read_to_string(&path)
            .with_context(|| format!("Failed to read argv.json at {}", path.display()))?;
        serde_json::from_str(&content)
            .unwrap_or_else(|_| serde_json::Map::new())
    } else {
        serde_json::Map::new()
    };

    // Merge the debug port
    obj.insert(
        "remote-debugging-port".to_string(),
        serde_json::Value::Number(serde_json::Number::from(debug_port)),
    );

    let content = serde_json::to_string_pretty(&serde_json::Value::Object(obj))?;
    std::fs::write(&path, content)
        .with_context(|| format!("Failed to write argv.json at {}", path.display()))?;

    Ok(())
}

/// Try to detect the argv.json path for an Electron app by bundle ID.
/// Checks common locations and returns the first that exists (or a best guess).
pub fn detect_argv_path(bundle_id: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let app_name = bundle_id.split('.').last().unwrap_or(bundle_id).to_lowercase();

    let candidates = vec![
        format!("{}/.{}/argv.json", home, app_name),
        format!("{}/.config/{}/argv.json", home, app_name),
        format!("{}/Library/Application Support/{}/argv.json", home, bundle_id),
    ];

    for candidate in &candidates {
        if Path::new(candidate).exists() {
            // Return tilde-shortened form
            return candidate.replacen(&home, "~", 1);
        }
    }

    // Best guess: ~/.appname/argv.json (most common)
    format!("~/.{}/argv.json", app_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_configure_argv_creates_file() {
        let dir = tempfile::tempdir().unwrap();
        let argv_path = dir.path().join("argv.json").to_str().unwrap().to_string();
        configure_argv_json(&argv_path, 9222).unwrap();
        let content = std::fs::read_to_string(&argv_path).unwrap();
        let json: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(json["remote-debugging-port"], 9222);
    }

    #[test]
    fn test_configure_argv_merges_existing() {
        let dir = tempfile::tempdir().unwrap();
        let argv_path = dir.path().join("argv.json").to_str().unwrap().to_string();
        // Write existing content
        std::fs::write(&argv_path, r#"{"enable-logging": true}"#).unwrap();
        configure_argv_json(&argv_path, 9333).unwrap();
        let content = std::fs::read_to_string(&argv_path).unwrap();
        let json: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(json["remote-debugging-port"], 9333);
        assert_eq!(json["enable-logging"], true); // preserved
    }

    #[test]
    fn test_expand_tilde() {
        let home = std::env::var("HOME").unwrap_or_default();
        let expanded = expand_path("~/.config/test");
        assert!(expanded.starts_with(&home));
    }
}
