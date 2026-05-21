<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { EditorState } from "@codemirror/state";
  import { EditorView, keymap, lineNumbers, highlightActiveLine } from "@codemirror/view";
  import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
  import { css } from "@codemirror/lang-css";
  import { oneDark } from "@codemirror/theme-one-dark";

  interface Props {
    value: string;
    onchange?: (value: string) => void;
  }

  let { value = "", onchange }: Props = $props();

  let editorEl: HTMLDivElement;
  let view: EditorView | null = null;

  onMount(() => {
    const updateListener = EditorView.updateListener.of((update) => {
      if (update.docChanged) {
        onchange?.(update.state.doc.toString());
      }
    });

    const state = EditorState.create({
      doc: value,
      extensions: [
        oneDark,
        lineNumbers(),
        highlightActiveLine(),
        history(),
        keymap.of([...defaultKeymap, ...historyKeymap]),
        css(),
        updateListener,
        EditorView.theme({
          "&": {
            height: "100%",
            fontSize: "13px",
            fontFamily: "'SF Mono', 'Fira Code', monospace",
          },
          ".cm-scroller": { overflow: "auto" },
          ".cm-content": { padding: "8px 0" },
        }),
      ],
    });

    view = new EditorView({ state, parent: editorEl });
  });

  onDestroy(() => view?.destroy());

  // Sync external value changes without losing cursor position
  $effect(() => {
    if (view && value !== view.state.doc.toString()) {
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: value },
      });
    }
  });
</script>

<div class="editor-wrap" bind:this={editorEl}></div>

<style>
  .editor-wrap {
    height: 100%;
    overflow: hidden;
    border-radius: 8px;
    border: 1px solid var(--border);
  }
</style>
