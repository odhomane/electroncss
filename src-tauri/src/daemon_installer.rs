use anyhow::{Context, Result};
use std::path::PathBuf;
use std::process::Command;

pub fn support_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home)
        .join("Library")
        .join("Application Support")
        .join("ElectronCSS")
}

pub fn daemon_binary_path() -> PathBuf {
    support_dir().join("electroncss-daemon")
}

pub fn launch_agent_plist_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home)
        .join("Library")
        .join("LaunchAgents")
        .join("com.electroncss.daemon.plist")
}

pub fn is_daemon_installed() -> bool {
    daemon_binary_path().exists() && launch_agent_plist_path().exists()
}

/// Get the path to the bundled sidecar binary inside the .app bundle.
/// In development, falls back to the Cargo build output.
pub fn bundled_daemon_path() -> Result<PathBuf> {
    // In a built .app, our binary lives at Contents/MacOS/ElectronCSS,
    // and the sidecar is at Contents/MacOS/electroncss-daemon.
    let exe = std::env::current_exe().context("Cannot determine current exe path")?;
    let sibling = exe
        .parent()
        .context("Cannot find exe parent dir")?
        .join("electroncss-daemon");

    if sibling.exists() {
        return Ok(sibling);
    }

    // Development fallback: look in Cargo target dir
    let cargo_target = std::env::current_dir()
        .unwrap_or_default()
        .join("target")
        .join("debug")
        .join("electroncss-daemon");

    if cargo_target.exists() {
        return Ok(cargo_target);
    }

    anyhow::bail!(
        "Could not find electroncss-daemon binary (tried {:?} and {:?})",
        sibling,
        cargo_target
    )
}

fn plist_content(daemon_path: &PathBuf) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.electroncss.daemon</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
    <key>StandardOutPath</key>
    <string>{}/Library/Logs/ElectronCSS/daemon.log</string>
    <key>StandardErrorPath</key>
    <string>{}/Library/Logs/ElectronCSS/daemon-error.log</string>
</dict>
</plist>"#,
        daemon_path.display(),
        std::env::var("HOME").unwrap_or_default(),
        std::env::var("HOME").unwrap_or_default(),
    )
}

/// Copy the sidecar daemon to ~/Library/Application Support/ElectronCSS/,
/// write the LaunchAgent plist, and load it with launchctl.
pub fn install_daemon() -> Result<()> {
    let src = bundled_daemon_path()?;
    let dst = daemon_binary_path();

    // Ensure directories exist
    std::fs::create_dir_all(dst.parent().unwrap())
        .context("Failed to create Application Support/ElectronCSS")?;

    let home = std::env::var("HOME").unwrap_or_default();
    std::fs::create_dir_all(format!("{}/Library/Logs/ElectronCSS", home))
        .context("Failed to create log directory")?;

    // Copy binary
    std::fs::copy(&src, &dst)
        .with_context(|| format!("Failed to copy daemon binary from {:?} to {:?}", src, dst))?;

    // Make executable
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&dst)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&dst, perms)?;
    }

    // Write plist
    let plist_path = launch_agent_plist_path();
    std::fs::create_dir_all(plist_path.parent().unwrap())
        .context("Failed to create LaunchAgents directory")?;
    std::fs::write(&plist_path, plist_content(&dst))
        .context("Failed to write LaunchAgent plist")?;

    // Load the LaunchAgent
    let status = Command::new("launchctl")
        .args(["load", plist_path.to_str().unwrap()])
        .status()
        .context("Failed to run launchctl")?;

    if !status.success() {
        anyhow::bail!("launchctl load failed with status: {}", status);
    }

    Ok(())
}

/// Unload the LaunchAgent and remove the installed files.
pub fn uninstall_daemon() -> Result<()> {
    let plist_path = launch_agent_plist_path();

    if plist_path.exists() {
        let _ = Command::new("launchctl")
            .args(["unload", plist_path.to_str().unwrap()])
            .status();
        std::fs::remove_file(&plist_path).ok();
    }

    let binary = daemon_binary_path();
    if binary.exists() {
        std::fs::remove_file(&binary).ok();
    }

    Ok(())
}

/// Start the daemon directly (for dev / manual start when not a LaunchAgent).
pub fn start_daemon_process() -> Result<()> {
    let binary = if daemon_binary_path().exists() {
        daemon_binary_path()
    } else {
        bundled_daemon_path()?
    };

    std::process::Command::new(&binary)
        .spawn()
        .with_context(|| format!("Failed to start daemon at {:?}", binary))?;

    Ok(())
}
