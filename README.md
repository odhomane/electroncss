<p align="center">
  <img src="src-tauri/icons/icon.png" width="96" alt="ElectronCSS logo" />
</p>

<h1 align="center">ElectronCSS</h1>

<p align="center">
  Inject custom CSS into any Electron app via Chrome DevTools Protocol — without touching the app bundle.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/macOS-only-lightgrey?logo=apple" />
  <img src="https://img.shields.io/badge/built_with-Rust_%2B_Tauri_2-orange?logo=rust" />
  <img src="https://img.shields.io/badge/frontend-Svelte_5-ff3e00?logo=svelte" />
  <img src="https://img.shields.io/badge/license-MIT-blue" />
</p>

---

## What it does

Electron apps expose no theming API. ElectronCSS connects to each app's [Chrome DevTools Protocol](https://chromedevtools.github.io/devtools-protocol/) WebSocket and injects a `<style>` tag into every renderer window — automatically, at login, for as long as the app is running.

Your CSS lives in `~/.config/electroncss/<bundle-id>/custom.css`. It survives app updates because nothing in the app bundle is ever touched.

## Features

- **Menubar app** — lives in your menu bar, out of your Dock
- **Left-click** → quick status popover for all configured apps
- **Right-click** → native context menu with live status, Open Settings, Quit
- **Settings window** — CodeMirror 6 CSS editor with syntax highlighting per app
- **Live reload** — save your CSS file and injection updates instantly
- **Re-injects on page reload** — subscribes to `Page.loadEventFired` via CDP
- **LaunchAgent** — background daemon starts at login, no terminal needed
- **Any Electron app** — not limited to one app

## How it works

```
ElectronCSS.app (Tauri 2 + Svelte)
    │  settings UI, menubar popover
    │  Unix socket IPC
    ▼
electroncss-daemon (Rust binary, LaunchAgent)
    │  polls for configured debug ports every 2s
    │  connects via CDP WebSocket
    ▼
Target Electron App
    └─ <style id="electroncss-…"> injected into every renderer
```

The daemon is a separate ~5 MB Rust binary registered as a LaunchAgent. It runs at login whether or not the GUI is open. When you quit the settings app, CSS injection keeps working.

## Install

### Homebrew (coming soon)
```bash
brew install --cask electroncss
```

### Manual
Download the latest `.dmg` from [Releases](../../releases), drag `ElectronCSS.app` to `/Applications`, and open it.

On first launch, click **Install & Enable** to register the background daemon.

## Adding your first app

1. Open ElectronCSS → **Add App**
2. Enter the bundle ID (e.g. `com.google.antigravity`) and app name
3. Check **Auto-write debug port to argv.json** — ElectronCSS writes `"remote-debugging-port": 9222` to the app's argv file
4. Relaunch the target app once
5. The status dot turns **green** and CSS is injected automatically

> **Note:** Some apps use a random debug port instead of reading `argv.json`. ElectronCSS detects the open port automatically.

## CSS file location

```
~/.config/electroncss/<bundle-id>/custom.css
```

Edit this file directly or use the built-in CodeMirror editor. Changes are live-reloaded into the running app immediately.

**Example — IBM Plex Sans Medium on Antigravity:**
```css
/* ElectronCSS — Antigravity */
* {
  font-family: "IBM Plex Sans Medium", "IBM Plex Sans", sans-serif !important;
}
```

## IPC reference

The daemon listens on `~/.config/electroncss/daemon.sock`. You can talk to it directly:

```bash
# List configured apps + live status
echo '{"cmd":"list_profiles"}' | nc -U ~/.config/electroncss/daemon.sock

# Force re-inject CSS
echo '{"cmd":"reload_css","bundle_id":"com.google.antigravity"}' | nc -U ~/.config/electroncss/daemon.sock

# Toggle injection off
echo '{"cmd":"set_enabled","bundle_id":"com.google.antigravity","enabled":false}' | nc -U ~/.config/electroncss/daemon.sock

# Daemon health check
echo '{"cmd":"ping"}' | nc -U ~/.config/electroncss/daemon.sock
```

## Config files

| Path | Purpose |
|------|---------|
| `~/.config/electroncss/config.json` | App profiles |
| `~/.config/electroncss/<bundle-id>/custom.css` | Per-app CSS |
| `~/.config/electroncss/daemon.sock` | IPC Unix socket |
| `~/Library/Application Support/ElectronCSS/electroncss-daemon` | Installed daemon binary |
| `~/Library/LaunchAgents/com.electroncss.daemon.plist` | Login item |
| `~/Library/Logs/ElectronCSS/daemon.log` | Daemon logs |

## Building from source

**Requirements:** Rust 1.75+, Node.js 18+, Xcode Command Line Tools

```bash
git clone https://github.com/odhomane/electroncss
cd electroncss

# Install JS deps
npm install

# Dev mode (hot-reload)
cargo tauri dev

# Release build
cargo tauri build

# Run tests
cargo test -p electroncss-daemon
```

## Project structure

```
electroncss/
├── daemon/               # Standalone Rust binary — CDP injection daemon
│   └── src/
│       ├── cdp.rs        # CDP WebSocket client + injection loop
│       ├── config.rs     # Config read/write
│       ├── injector.rs   # Per-app connection lifecycle
│       ├── ipc.rs        # Unix socket IPC server
│       ├── state.rs      # Shared async state
│       └── watcher.rs    # Port polling (lsof)
├── src-tauri/            # Tauri 2 app — menubar GUI
│   └── src/
│       ├── lib.rs        # Tray setup, left/right click handlers
│       ├── commands.rs   # Tauri commands exposed to frontend
│       ├── ipc_client.rs # Unix socket client to daemon
│       ├── daemon_installer.rs  # LaunchAgent install/uninstall
│       └── argv_configurator.rs # argv.json read/write
└── src/                  # Svelte 5 frontend
    ├── lib/
    │   ├── MenubarPopover.svelte
    │   ├── SettingsWindow.svelte
    │   ├── CSSEditor.svelte      # CodeMirror 6
    │   └── AddAppModal.svelte
    └── stores/profiles.ts        # IPC polling + state
```

## Roadmap

- [ ] Auto-discover running Electron apps (no manual bundle ID entry)
- [ ] Dynamic port discovery for apps that ignore `argv.json`
- [ ] Onboarding wizard (first-run experience)
- [ ] GitHub Actions — codesign + notarize + Homebrew Cask publish
- [ ] CSS import from URL
- [ ] Multi-profile support per app (light/dark themes)

## License

MIT — see [LICENSE](LICENSE)
