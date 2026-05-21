# ElectronCSS — Design Spec

**Date:** 2026-05-21  
**Status:** Approved  
**Stack:** Rust · Tauri · Svelte · CDP

---

## 1. Problem Statement

Electron apps expose no sanctioned theming API. The only update-proof way to restyle them is to inject CSS at runtime via the Chrome DevTools Protocol (CDP), which Electron apps can expose via `--remote-debugging-port`. ElectronCSS automates this: configure once, injection persists across app updates and reboots.

---

## 2. Architecture — Approach B (Tauri GUI + Sidecar Daemon)

Two Rust binaries ship inside one `.app` bundle, distributed as a signed `.dmg`:

```
ElectronCSS.app
├── Contents/MacOS/ElectronCSS          ← Tauri GUI process
└── Contents/MacOS/electroncss-daemon   ← sidecar, extracted at first launch
```

On first launch the GUI:
1. Copies `electroncss-daemon` to `~/Library/Application Support/ElectronCSS/electroncss-daemon`
2. Writes `~/Library/LaunchAgents/com.electroncss.daemon.plist`
3. Calls `launchctl load` to start the daemon immediately

After that the daemon runs at every login whether or not the GUI is open. The GUI is optional — a configuration surface only.

---

## 3. Component Breakdown

### 3.1 `electroncss-daemon` (Rust binary, ~3–5 MB)

| Module | Responsibility |
|--------|---------------|
| `watcher` | Polls every 2 s via `lsof -i :<port>` for each configured debug port. Fires `AppLaunched` event when a port opens, `AppClosed` when it disappears. |
| `cdp` | HTTP GET `http://localhost:{port}/json` to list renderer targets. Opens a WebSocket per target via `tokio-tungstenite`. Sends CDP JSON-RPC messages. |
| `injector` | Builds idempotent JS snippet that upserts `<style id="electroncss-{bundle-id}">`. Calls `Runtime.evaluate`. Subscribes to `Page.loadEventFired` for re-injection on reload. Also watches CSS file via `notify` crate — live-reloads on save. |
| `ipc_server` | Async Unix socket server at `~/.config/electroncss/daemon.sock`. Line-delimited JSON protocol. Handles: `list_profiles`, `get_status`, `reload_css`, `set_enabled`, `ping`. |
| `config` | Reads/writes `~/.config/electroncss/config.json`. Uses `serde_json`. |

**Key behaviours:**
- Exponential backoff on failed CDP connects (1 s → 2 s → 4 s → max 30 s)
- Injection is idempotent: re-running `Runtime.evaluate` replaces the existing `<style>` tag, never duplicates
- When an app closes, WebSocket connections are dropped and status reverts to `waiting`
- If the CSS file is missing, daemon logs a warning and skips injection (does not crash)

### 3.2 `ElectronCSS.app` (Tauri 2, Rust backend + Svelte frontend)

**Tauri Rust backend commands:**

| Command | Action |
|---------|--------|
| `install_daemon` | Extract sidecar, register LaunchAgent, `launchctl load` |
| `uninstall_daemon` | `launchctl unload`, delete plist and binary |
| `ipc_send(cmd)` | Connects to daemon socket, sends command, returns response |
| `configure_argv_json(bundle_id, port, argv_path)` | Reads existing argv.json (or `{}`), merges `{"remote-debugging-port": port}`, writes back |
| `add_profile(profile)` | Writes new app profile to `config.json` via daemon IPC |
| `remove_profile(bundle_id)` | Removes profile via daemon IPC |
| `save_css(bundle_id, css)` | Writes to `~/.config/electroncss/{bundle-id}/custom.css`, triggers `reload_css` IPC |

**Svelte frontend — two surfaces:**

1. **Menubar popover** (shown on tray icon click)
   - List of configured apps with live status dots (● green=connected, ● yellow=waiting, ● red=error)
   - Per-app enable/disable toggle
   - "Open Settings" button
   - "Reload CSS" per app

2. **Settings window** (dedicated `BrowserWindow`, resizable)
   - Left sidebar: app list + "Add App" button
   - Main panel: selected app's config
     - Bundle ID, app name, debug port (editable)
     - argv.json path (auto-detected or manual)
     - "Configure argv.json" button (writes debug port, prompts user to relaunch target app)
     - CodeMirror 6 CSS editor (syntax highlighting, auto-complete for CSS properties)
     - Save button (writes file + triggers live reload)
   - Status bar: daemon version, socket status

---

## 4. Data Model

### `~/.config/electroncss/config.json`

```json
{
  "version": 1,
  "apps": [
    {
      "bundle_id": "com.google.antigravity",
      "name": "Antigravity",
      "debug_port": 9222,
      "argv_path": "~/.antigravity/argv.json",
      "enabled": true
    }
  ]
}
```

### `~/.config/electroncss/{bundle_id}/custom.css`

Plain CSS file. Example for Antigravity:

```css
/* ElectronCSS — Antigravity */
* {
  font-family: "IBM Plex Sans Medium", sans-serif !important;
}
```

### File locations summary

| Path | Purpose |
|------|---------|
| `~/.config/electroncss/config.json` | App profiles |
| `~/.config/electroncss/{bundle-id}/custom.css` | Per-app CSS |
| `~/.config/electroncss/daemon.sock` | IPC Unix socket |
| `~/Library/Application Support/ElectronCSS/electroncss-daemon` | Extracted daemon binary |
| `~/Library/LaunchAgents/com.electroncss.daemon.plist` | Login item |

---

## 5. IPC Protocol

Line-delimited JSON over Unix domain socket. Request/response pairs:

```jsonc
// Request
{"cmd": "list_profiles"}

// Response
{"ok": true, "data": [
  {"bundle_id": "com.google.antigravity", "name": "Antigravity",
   "status": "connected", "port": 9222, "enabled": true}
]}
```

```jsonc
{"cmd": "reload_css", "bundle_id": "com.google.antigravity"}
{"ok": true}
```

```jsonc
{"cmd": "set_enabled", "bundle_id": "com.google.antigravity", "enabled": false}
{"ok": true}
```

```jsonc
{"cmd": "get_status"}
{"ok": true, "data": {"version": "0.1.0", "uptime_secs": 3821}}
```

---

## 6. CDP Injection Flow

```
daemon starts
  └─ for each enabled profile:
       └─ watcher polls lsof -i :{port} every 2s
            └─ port open detected
                 └─ GET http://localhost:{port}/json
                      └─ for each renderer target:
                           ├─ WebSocket connect to target.webSocketDebuggerUrl
                           ├─ Runtime.evaluate → inject <style> tag
                           └─ subscribe Page.loadEventFired
                                └─ on fire: Runtime.evaluate → re-inject
```

**CSS injection JS (sent via Runtime.evaluate):**

```javascript
(function() {
  const id = 'electroncss-com.google.antigravity';
  let el = document.getElementById(id);
  if (!el) {
    el = document.createElement('style');
    el.id = id;
    (document.head || document.documentElement).appendChild(el);
  }
  el.textContent = `__CSS_CONTENT__`;
})();
```

The `__CSS_CONTENT__` placeholder is replaced server-side with the contents of `custom.css`. This is idempotent: running it again updates the existing tag.

---

## 7. Error Handling

| Scenario | Behaviour |
|----------|-----------|
| Debug port not open yet | Retry with exponential backoff: 1 s, 2 s, 4 s, 8 s … max 30 s |
| Target app closes | Drop WebSocket, reset status to `waiting`, resume polling |
| CSS file missing | Log warning, skip injection, status shows `warning` in GUI |
| Daemon socket unreachable | GUI shows "Daemon not running" banner with "Start Daemon" button |
| argv.json write permission denied | GUI shows error dialog with instructions to check file permissions |
| CDP target returns error | Log error per target, continue with remaining targets |
| Port already in use by another app | Detect at startup, report conflict in GUI, suggest alternate port |

---

## 8. Repo Structure

```
electroncss/
├── Cargo.toml                   # Workspace: [daemon, src-tauri]
├── package.json                 # Tauri/Svelte frontend deps
├── vite.config.ts
│
├── daemon/                      # Standalone Rust crate
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs
│       ├── watcher.rs           # Port polling loop
│       ├── cdp.rs               # CDP WebSocket client
│       ├── injector.rs          # CSS injection + file watch
│       ├── ipc_server.rs        # Unix socket server
│       └── config.rs            # Config read/write
│
├── src-tauri/                   # Tauri app crate
│   ├── Cargo.toml
│   ├── tauri.conf.json          # Sidecar bundling config
│   └── src/
│       ├── main.rs
│       ├── daemon_installer.rs  # Extract binary, write plist, launchctl
│       ├── ipc_client.rs        # Unix socket client to daemon
│       ├── argv_configurator.rs # Write remote-debugging-port to argv.json
│       └── commands.rs          # Tauri #[command] exports
│
├── src/                         # Svelte frontend
│   ├── App.svelte
│   ├── lib/
│   │   ├── MenubarPopover.svelte
│   │   ├── SettingsWindow.svelte
│   │   ├── AppList.svelte
│   │   ├── AppProfile.svelte
│   │   └── CSSEditor.svelte     # CodeMirror 6 wrapper
│   └── stores/
│       └── profiles.ts          # Svelte store for app profiles + status
│
├── docs/
│   └── superpowers/specs/
│       └── 2026-05-21-electroncss-design.md
│
└── .github/
    └── workflows/
        └── release.yml          # Build → sign → notarize → publish DMG + Homebrew tap
```

---

## 9. Build & Distribution Pipeline

### 9.1 GitHub Actions (`release.yml`)

Triggered on `git tag v*`:

1. **Build daemon** — `cargo build --release -p electroncss-daemon` (macOS ARM64 + x86_64, universal binary via `lipo`)
2. **Build Tauri app** — `pnpm tauri build` (bundles daemon sidecar via `tauri.conf.json` `externalBin`)
3. **Code sign** — `codesign --deep --sign "Developer ID Application: ..."` (cert stored in GitHub Actions secrets)
4. **Notarize** — `xcrun notarytool submit` with Apple ID credentials from secrets
5. **Staple** — `xcrun stapler staple ElectronCSS.dmg`
6. **Publish** — upload DMG to GitHub Release
7. **Update Homebrew tap** — push updated `Casks/electroncss.rb` to `homebrew-electroncss` tap repo

### 9.2 Homebrew Cask (`electroncss.rb`)

```ruby
cask "electroncss" do
  version "0.1.0"
  sha256 "<sha256>"
  url "https://github.com/OWNER/electroncss/releases/download/v#{version}/ElectronCSS-#{version}.dmg"
  name "ElectronCSS"
  desc "Inject custom CSS into any Electron app via CDP"
  homepage "https://github.com/OWNER/electroncss"
  # OWNER = GitHub username/org to be set during project setup
  app "ElectronCSS.app"
end
```

Install: `brew install --cask electroncss`

---

## 10. First-Run UX Flow

1. User drags `ElectronCSS.app` to `/Applications` (or `brew install --cask electroncss`)
2. Opens app → onboarding sheet:
   - "ElectronCSS needs to install its background service. This runs at login and handles CSS injection."
   - [Install & Enable] button → calls `install_daemon`, shows success
3. "Add your first app":
   - User types bundle ID (e.g. `com.google.antigravity`) or picks from a **detected-apps list** — populated by scanning running processes via `ps aux | grep -i electron` and resolving bundle IDs via `mdls -name kMDItemCFBundleIdentifier`
   - ElectronCSS auto-detects argv.json path by checking `~/.<app-name>/argv.json` (Electron default) and `~/.config/<app-name>/argv.json`; falls back to manual entry
   - [Configure Debug Port] writes `argv.json`, prompts user to relaunch the target app
4. CSS editor opens with starter template for the app
5. User writes CSS, hits Save → live injection begins

---

## 11. Constraints & Non-Goals

- **macOS only** — no Linux/Windows support
- **No app bundle modifications** — only `argv.json` and `~/.config/` files are written
- **No network** — daemon operates entirely locally
- **Not a proxy** — CSS is injected via CDP, not via a proxy server intercepting requests
- **Electron apps only** — apps without a CDP debug port are out of scope
- **No extension/plugin system** (v1) — per-app CSS files are the only customization vector
