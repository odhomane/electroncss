use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppProfile {
    pub bundle_id: String,
    pub name: String,
    pub debug_port: u16,
    pub argv_path: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub version: u32,
    pub apps: Vec<AppProfile>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: 1,
            apps: vec![],
        }
    }
}

pub fn config_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".config").join("electroncss")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn css_path(bundle_id: &str) -> PathBuf {
    config_dir().join(bundle_id).join("custom.css")
}

pub fn socket_path() -> PathBuf {
    config_dir().join("daemon.sock")
}

pub fn read_config() -> Result<Config> {
    let path = config_path();
    if !path.exists() {
        return Ok(Config::default());
    }
    let content = std::fs::read_to_string(&path)?;
    Ok(serde_json::from_str(&content)?)
}

pub fn write_config(config: &Config) -> Result<()> {
    let path = config_path();
    std::fs::create_dir_all(path.parent().unwrap())?;
    let content = serde_json::to_string_pretty(config)?;
    std::fs::write(path, content)?;
    Ok(())
}

pub fn ensure_css_file(bundle_id: &str) -> Result<()> {
    let path = css_path(bundle_id);
    if !path.exists() {
        std::fs::create_dir_all(path.parent().unwrap())?;
        let starter = format!(
            "/* ElectronCSS — {} */\n/* Add your custom CSS here */\n",
            bundle_id
        );
        std::fs::write(&path, starter)?;
    }
    Ok(())
}

pub fn read_css(bundle_id: &str) -> Result<String> {
    let path = css_path(bundle_id);
    if !path.exists() {
        return Ok(String::new());
    }
    Ok(std::fs::read_to_string(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // Serialize all HOME-mutating tests to avoid race conditions
    static HOME_LOCK: Mutex<()> = Mutex::new(());

    fn with_temp_home<F: FnOnce()>(f: F) {
        let _guard = HOME_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("HOME", dir.path());
        f();
        // dir drops here, cleaning up temp files
    }

    #[test]
    fn test_default_config_roundtrip() {
        with_temp_home(|| {
            let config = Config::default();
            write_config(&config).unwrap();
            let loaded = read_config().unwrap();
            assert_eq!(loaded.version, 1);
            assert!(loaded.apps.is_empty());
        });
    }

    #[test]
    fn test_config_with_profiles() {
        with_temp_home(|| {
            let mut config = Config::default();
            config.apps.push(AppProfile {
                bundle_id: "com.example.app".to_string(),
                name: "Example".to_string(),
                debug_port: 9222,
                argv_path: "~/.example/argv.json".to_string(),
                enabled: true,
            });
            write_config(&config).unwrap();
            let loaded = read_config().unwrap();
            assert_eq!(loaded.apps.len(), 1);
            assert_eq!(loaded.apps[0].bundle_id, "com.example.app");
            assert_eq!(loaded.apps[0].debug_port, 9222);
        });
    }

    #[test]
    fn test_missing_config_returns_default() {
        with_temp_home(|| {
            let config = read_config().unwrap();
            assert!(config.apps.is_empty());
        });
    }

    #[test]
    fn test_css_path() {
        with_temp_home(|| {
            let path = css_path("com.google.antigravity");
            assert!(path.ends_with("com.google.antigravity/custom.css"));
        });
    }
}
