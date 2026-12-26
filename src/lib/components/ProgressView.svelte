<script lang="ts">
  import { messageText } from "../api";
  import { t } from "../i18n/index.svelte";
  import { app, formatBytes } from "../state.svelte";

  let { task }: { task: string } = $props();

  const events = $derived(app.progress.filter((e) => e.task === task));
  const entry = $derived.by(() => {
    const last = events.at(-1);
    return last?.kind === "entry" ? last : null;
  });
  const lines = $derived(events.filter((e) => e.kind !== "entry").slice(-6));
</script>

{#if events.length > 0}
  <div class="progress" aria-live="polite">
    {#each lines as line, i (i)}
      <div class="line">
        {#if line.kind === "step"}
          <strong>{t("progress.step", { index: line.index, total: line.total, title: line.title })}</strong>
        {:else if line.kind === "done"}
          ✓ {line.text} <span class="muted">({(line.millis / 1000).toFixed(1)} s)</span>
        {:else if line.kind === "report"}
          {messageText(line.message)}
        {:else if line.kind === "message"}
          {line.text}
        {/if}
      </div>
    {/each}
    {#if entry}
      {const pct = $derived(entry.total > 0 ? Math.min(100, (entry.done / entry.total) * 100) : 0)}
      <div class="bar" role="progressbar" aria-valuenow={Math.round(pct)} aria-valuemin={0} aria-valuemax={100}>
        <span style:width="{pct}%"></span>
      </div>
      <div class="small muted mono">
        {#if task === "copy" || task === "update"}
          {entry.total > entry.done
            ? t("progress.bytes", { done: formatBytes(entry.done), total: formatBytes(entry.total) })
            : formatBytes(entry.done)}
        {:else}
          {entry.done} / {entry.total} {entry.name}
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .progress {
    background: var(--surface-2);
    border-radius: 10px;
    padding: 0.7rem 0.8rem;
    margin: 0.6rem 0;
    font-size: 0.875rem;
  }
  .line {
    margin-bottom: 0.2rem;
    overflow-wrap: anywhere;
  }
  .bar {
    height: 6px;
    border-radius: 3px;
    background: var(--border);
    overflow: hidden;
    margin: 0.5rem 0 0.3rem;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
    transition: width 120ms linear;
  }
</style>
