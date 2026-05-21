<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { profiles, daemonStatus, startPolling, stopPolling, toggleEnabled, reloadCss } from "../stores/profiles";
  import { invoke } from "@tauri-apps/api/core";

  onMount(() => startPolling(2000));
  onDestroy(() => stopPolling());

  async function openSettings() {
    await invoke("open_settings_window");
  }
</script>

<div class="popover">
  <div class="header">
    <div class="brand">
      <span class="brand-dot" class:online={$daemonStatus.running}></span>
      ElectronCSS
    </div>
    <button class="settings-btn" onclick={openSettings} title="Open Settings">⚙</button>
  </div>

  {#if !$daemonStatus.running}
    <div class="daemon-warning">
      <span>⚠ Daemon not running</span>
      <button onclick={() => invoke("start_daemon")}>Start</button>
    </div>
  {/if}

  {#if $profiles.length === 0}
    <div class="empty">
      <p>No apps configured.</p>
      <button class="primary" onclick={openSettings}>Add App</button>
    </div>
  {:else}
    <ul class="app-list">
      {#each $profiles as app}
        <li class="app-row">
          <span class="status-dot {app.status}"></span>
          <div class="app-info">
            <span class="app-name">{app.name}</span>
            <span class="app-status">{app.status}</span>
          </div>
          <div class="row-actions">
            {#if app.status === "connected"}
              <button class="icon-btn" onclick={() => reloadCss(app.bundle_id)} title="Reload CSS">↺</button>
            {/if}
            <label class="toggle">
              <input
                type="checkbox"
                checked={app.enabled}
                onchange={() => toggleEnabled(app.bundle_id)}
              />
              <span class="slider"></span>
            </label>
          </div>
        </li>
      {/each}
    </ul>
  {/if}

  <div class="footer">
    <button class="settings-link" onclick={openSettings}>Open Settings →</button>
  </div>
</div>

<style>
  .popover {
    width: 280px;
    background: var(--bg);
    border-radius: 12px;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }

  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 16px 12px;
    border-bottom: 1px solid var(--border);
  }

  .brand {
    font-weight: 600;
    font-size: 14px;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .brand-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-muted);
  }

  .brand-dot.online {
    background: var(--green);
    box-shadow: 0 0 6px var(--green);
  }

  .settings-btn {
    background: none;
    font-size: 16px;
    padding: 2px 6px;
    color: var(--text-muted);
  }

  .settings-btn:hover { color: var(--text); background: none; }

  .daemon-warning {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 16px;
    background: color-mix(in srgb, var(--red) 15%, transparent);
    font-size: 12px;
    color: var(--red);
  }

  .empty {
    padding: 24px 16px;
    text-align: center;
    color: var(--text-muted);
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .app-list {
    list-style: none;
    padding: 8px 0;
    flex: 1;
  }

  .app-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 16px;
    transition: background 0.1s;
  }

  .app-row:hover { background: var(--bg3); }

  .app-info {
    flex: 1;
    min-width: 0;
  }

  .app-name {
    display: block;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .app-status {
    font-size: 11px;
    color: var(--text-muted);
    text-transform: capitalize;
  }

  .row-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .icon-btn {
    background: none;
    padding: 2px 4px;
    font-size: 14px;
    color: var(--text-muted);
  }

  .icon-btn:hover { color: var(--accent); background: none; }

  /* Toggle switch */
  .toggle {
    position: relative;
    display: inline-block;
    width: 32px;
    height: 18px;
    margin: 0;
  }

  .toggle input { display: none; }

  .slider {
    position: absolute;
    inset: 0;
    background: var(--border);
    border-radius: 18px;
    cursor: pointer;
    transition: background 0.2s;
  }

  .slider::before {
    content: "";
    position: absolute;
    width: 12px;
    height: 12px;
    left: 3px;
    top: 3px;
    background: white;
    border-radius: 50%;
    transition: transform 0.2s;
  }

  .toggle input:checked + .slider { background: var(--accent); }
  .toggle input:checked + .slider::before { transform: translateX(14px); }

  .footer {
    padding: 10px 16px;
    border-top: 1px solid var(--border);
  }

  .settings-link {
    background: none;
    color: var(--accent);
    font-size: 12px;
    padding: 0;
    width: 100%;
    text-align: left;
  }

  .settings-link:hover { background: none; text-decoration: underline; }
</style>
