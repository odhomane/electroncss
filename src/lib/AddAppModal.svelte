<script lang="ts">
  import { addProfile, configureArgvJson } from "../stores/profiles";

  interface Props {
    onclose: () => void;
  }

  let { onclose }: Props = $props();

  let name = $state("");
  let bundleId = $state("");
  let debugPort = $state(9222);
  let argvPath = $state("");
  let configureArgv = $state(true);
  let saving = $state(false);
  let error = $state("");

  // Auto-fill argv path from bundle ID — only when it looks complete (≥2 dots)
  function guessArgvPath(bid: string) {
    if (!bid) return "";
    const appName = bid.split(".").pop() || bid;
    return `~/.${appName.toLowerCase()}/argv.json`;
  }

  let argvAutoFilled = $state(false);

  $effect(() => {
    // Only auto-fill when bundle ID has at least 2 dots (looks complete)
    // and user hasn't manually edited the argv path
    const looksComplete = bundleId.split(".").length >= 3;
    if (looksComplete && (!argvPath || argvAutoFilled)) {
      argvPath = guessArgvPath(bundleId);
      argvAutoFilled = true;
    }
  });

  async function save() {
    if (!bundleId.trim() || !name.trim()) {
      error = "Bundle ID and Name are required.";
      return;
    }
    saving = true;
    error = "";
    try {
      await addProfile({
        bundle_id: bundleId.trim(),
        name: name.trim(),
        debug_port: debugPort,
        argv_path: argvPath.trim(),
        enabled: true,
      });
      if (configureArgv && argvPath) {
        await configureArgvJson(bundleId.trim(), debugPort, argvPath.trim());
      }
      onclose();
    } catch (e: any) {
      error = e?.message ?? String(e);
    } finally {
      saving = false;
    }
  }
</script>

<div class="overlay" role="dialog" aria-modal="true">
  <div class="modal">
    <div class="modal-header">
      <h2>Add App</h2>
      <button class="close-btn" onclick={onclose}>✕</button>
    </div>

    <div class="modal-body">
      <div class="field">
        <label for="app-name">App Name</label>
        <input id="app-name" bind:value={name} placeholder="e.g. Antigravity" />
      </div>

      <div class="field">
        <label for="bundle-id">Bundle ID</label>
        <input id="bundle-id" bind:value={bundleId} placeholder="e.g. com.google.antigravity" />
      </div>

      <div class="field row">
        <div class="field-item">
          <label for="debug-port">Debug Port</label>
          <input id="debug-port" type="number" bind:value={debugPort} min="1024" max="65535" />
        </div>
      </div>

      <div class="field">
        <label for="argv-path">argv.json Path</label>
        <input id="argv-path" bind:value={argvPath} placeholder="~/.appname/argv.json" />
        <span class="hint">Where Electron reads launch flags from</span>
      </div>

      <div class="field checkbox-field">
        <label class="checkbox-label">
          <input type="checkbox" bind:checked={configureArgv} />
          Auto-write debug port to argv.json
        </label>
        <span class="hint">Adds <code>"remote-debugging-port": {debugPort}</code> to the file. You'll need to relaunch the target app once.</span>
      </div>

      {#if error}
        <div class="error">{error}</div>
      {/if}
    </div>

    <div class="modal-footer">
      <button onclick={onclose}>Cancel</button>
      <button class="primary" onclick={save} disabled={saving}>
        {saving ? "Saving…" : "Add App"}
      </button>
    </div>
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.6);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
  }

  .modal {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 12px;
    width: 420px;
    max-width: 95vw;
    overflow: hidden;
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 20px;
    border-bottom: 1px solid var(--border);
  }

  h2 { font-size: 15px; font-weight: 600; }

  .close-btn {
    background: none;
    color: var(--text-muted);
    padding: 2px 6px;
    font-size: 13px;
  }

  .modal-body {
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .field { display: flex; flex-direction: column; gap: 4px; }

  .field.row { flex-direction: row; gap: 12px; }
  .field-item { flex: 1; display: flex; flex-direction: column; gap: 4px; }

  .hint {
    font-size: 11px;
    color: var(--text-muted);
    margin-top: 2px;
  }

  .hint code {
    background: var(--bg3);
    padding: 1px 4px;
    border-radius: 3px;
    font-size: 11px;
  }

  .checkbox-field { gap: 6px; }

  .checkbox-label {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--text);
    text-transform: none;
    letter-spacing: 0;
    cursor: pointer;
  }

  .checkbox-label input[type="checkbox"] {
    width: auto;
    cursor: pointer;
  }

  .error {
    background: color-mix(in srgb, var(--red) 15%, transparent);
    color: var(--red);
    padding: 8px 12px;
    border-radius: 6px;
    font-size: 12px;
  }

  .modal-footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 14px 20px;
    border-top: 1px solid var(--border);
  }
</style>
