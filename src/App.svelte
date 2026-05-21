<script lang="ts">
  import "../src/app.css";
  import MenubarPopover from "./lib/MenubarPopover.svelte";
  import SettingsWindow from "./lib/SettingsWindow.svelte";

  // Tauri passes `?window=popover` or `?window=settings` in the URL
  const params = new URLSearchParams(window.location.search);
  const windowType = params.get("window") ?? "settings";
</script>

{#if windowType === "popover"}
  <MenubarPopover />
{:else}
  <SettingsWindow />
{/if}

<style>
  :global(body) {
    margin: 0;
    padding: 0;
    overflow: hidden;
    background: var(--bg);
  }
</style>
