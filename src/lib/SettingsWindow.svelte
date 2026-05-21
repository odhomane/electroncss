<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import {
    profiles,
    daemonStatus,
    selectedBundleId,
    startPolling,
    stopPolling,
    toggleEnabled,
    reloadCss,
    removeProfile,
    saveCss,
    getCss,
    installDaemon,
    uninstallDaemon,
  } from "../stores/profiles";
  import CSSEditor from "./CSSEditor.svelte";
  import AddAppModal from "./AddAppModal.svelte";

  onMount(() => startPolling(2000));
  onDestroy(() => stopPolling());

  let showAddModal = $state(false);
  let css = $state("");
  let cssDirty = $state(false);
  let saving = $state(false);

  const selected = $derived($profiles.find((p) => p.bundle_id === $selectedBundleId) ?? null);

  // Load CSS when selection changes
  $effect(() => {
    if ($selectedBundleId) {
      getCss($selectedBundleId).then((c) => {
        css = c;
        cssDirty = false;
      });
    }
  });

  function onCssChange(value: string) {
    css = value;
    cssDirty = true;
  }

  async function saveCurrentCss() {
    if (!$selectedBundleId) return;
    saving = true;
    try {
      await saveCss($selectedBundleId, css);
      cssDirty = false;
    } finally {
      saving = false;
    }
  }
</script>

<div class="layout">
  <!-- Sidebar -->
  <aside class="sidebar">
    <div class="sidebar-header">
      <span class="brand">ElectronCSS</span>
      <div
        class="daemon-status"
        class:online={$daemonStatus.running}
        title={$daemonStatus.running ? `Daemon v${$daemonStatus.version ?? "?"}` : "Daemon not running"}
      >
        <span class="status-dot {$daemonStatus.running ? 'connected' : 'error'}"></span>
      </div>
    </div>

    <ul class="app-list">
      {#each $profiles as app}
        <li
          class="app-item"
          class:selected={app.bundle_id === $selectedBundleId}
          role="button"
          tabindex="0"
          onclick={() => selectedBundleId.set(app.bundle_id)}
          onkeydown={(e) => e.key === "Enter" && selectedBundleId.set(app.bundle_id)}
        >
          <span class="status-dot {app.status}"></span>
          <div class="app-info">
            <span class="app-name">{app.name}</span>
            <span class="app-bid">{app.bundle_id}</span>
          </div>
        </li>
      {/each}
    </ul>

    <div class="sidebar-footer">
      <button class="primary full-width" onclick={() => (showAddModal = true)}>+ Add App</button>
    </div>
  </aside>

  <!-- Main panel -->
  <main class="main">
    {#if !selected}
      <div class="empty-state">
        <div class="empty-icon">🎨</div>
        <h3>No app selected</h3>
        <p>Select an app from the sidebar or add a new one.</p>
        <button class="primary" onclick={() => (showAddModal = true)}>Add App</button>
      </div>
    {:else}
      <div class="app-header">
        <div>
          <h2>{selected.name}</h2>
          <span class="bid">{selected.bundle_id}</span>
        </div>
        <div class="header-actions">
          <span class="status-badge {selected.status}">{selected.status}</span>
          <button onclick={() => reloadCss(selected.bundle_id)} title="Reload CSS">↺ Reload</button>
          <button
            class={selected.enabled ? "" : "primary"}
            onclick={() => toggleEnabled(selected.bundle_id)}
          >
            {selected.enabled ? "Disable" : "Enable"}
          </button>
          <button class="danger" onclick={() => removeProfile(selected.bundle_id)}>Remove</button>
        </div>
      </div>

      <div class="app-meta">
        <div class="meta-item">
          <span class="meta-label">Debug Port</span>
          <code>{selected.debug_port}</code>
        </div>
        <div class="meta-item">
          <span class="meta-label">argv.json</span>
          <code class="path">{selected.argv_path || "—"}</code>
        </div>
      </div>

      <div class="editor-section">
        <div class="editor-toolbar">
          <span class="editor-label">custom.css</span>
          <div class="editor-actions">
            {#if cssDirty}
              <span class="dirty-dot" title="Unsaved changes">●</span>
            {/if}
            <button
              class="primary"
              onclick={saveCurrentCss}
              disabled={saving || !cssDirty}
            >
              {saving ? "Saving…" : "Save & Inject"}
            </button>
          </div>
        </div>
        <div class="editor-wrap">
          <CSSEditor {css} onchange={onCssChange} />
        </div>
      </div>
    {/if}
  </main>
</div>

{#if showAddModal}
  <AddAppModal onclose={() => (showAddModal = false)} />
{/if}

<style>
  .layout {
    display: flex;
    height: 100vh;
    overflow: hidden;
  }

  /* Sidebar */
  .sidebar {
    width: 220px;
    flex-shrink: 0;
    background: var(--bg2);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
  }

  .sidebar-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px;
    border-bottom: 1px solid var(--border);
  }

  .brand { font-weight: 700; font-size: 14px; }

  .app-list {
    list-style: none;
    flex: 1;
    overflow-y: auto;
    padding: 8px 0;
  }

  .app-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    cursor: pointer;
    border-radius: 6px;
    margin: 2px 6px;
    transition: background 0.1s;
  }

  .app-item:hover { background: var(--bg3); }
  .app-item.selected { background: color-mix(in srgb, var(--accent) 20%, transparent); }

  .app-info { min-width: 0; flex: 1; }
  .app-name { display: block; font-size: 13px; font-weight: 500; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .app-bid { display: block; font-size: 10px; color: var(--text-muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }

  .sidebar-footer { padding: 12px; border-top: 1px solid var(--border); }
  .full-width { width: 100%; }

  /* Main panel */
  .main {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .empty-state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--text-muted);
    text-align: center;
  }

  .empty-icon { font-size: 40px; }
  .empty-state h3 { font-size: 16px; color: var(--text); }
  .empty-state p { font-size: 13px; }

  .app-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 20px;
    border-bottom: 1px solid var(--border);
    gap: 12px;
  }

  .app-header h2 { font-size: 15px; font-weight: 600; }
  .bid { font-size: 11px; color: var(--text-muted); font-family: monospace; }

  .header-actions { display: flex; align-items: center; gap: 8px; }

  .status-badge {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 20px;
    font-weight: 500;
    text-transform: capitalize;
  }
  .status-badge.connected { background: color-mix(in srgb, var(--green) 20%, transparent); color: var(--green); }
  .status-badge.waiting { background: color-mix(in srgb, var(--yellow) 20%, transparent); color: var(--yellow); }
  .status-badge.error { background: color-mix(in srgb, var(--red) 20%, transparent); color: var(--red); }
  .status-badge.disabled { background: var(--bg3); color: var(--text-muted); }

  .app-meta {
    display: flex;
    gap: 24px;
    padding: 10px 20px;
    background: var(--bg2);
    border-bottom: 1px solid var(--border);
  }

  .meta-item { display: flex; align-items: center; gap: 8px; }
  .meta-label { font-size: 11px; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.05em; }
  .meta-item code { font-size: 12px; background: var(--bg3); padding: 2px 6px; border-radius: 4px; }
  .path { max-width: 300px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .editor-section {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    padding: 16px 20px;
    gap: 10px;
  }

  .editor-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .editor-label { font-size: 11px; color: var(--text-muted); font-family: monospace; }
  .editor-actions { display: flex; align-items: center; gap: 8px; }

  .dirty-dot { color: var(--yellow); font-size: 10px; }

  .editor-wrap { flex: 1; overflow: hidden; }
</style>
