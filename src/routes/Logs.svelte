<script lang="ts">
  import { tick } from "svelte";
  import { api, errorText, type LogLevel } from "../lib/api";
  import { app, formatTime } from "../lib/state.svelte";

  const levels: LogLevel[] = ["error", "warn", "info", "debug", "trace"];
  let minimum = $state<LogLevel>("info");
  let follow = $state(true);
  let message = $state<{ text: string; tone: string } | null>(null);
  let list = $state<HTMLElement | null>(null);

  const visible = $derived.by(() => {
    const max = levels.indexOf(minimum);
    return app.logs.filter((l) => levels.indexOf(l.level) <= max).slice(-1500);
  });

  $effect(() => {
    // Re-run whenever the visible lines change.
    void visible.length;
    if (follow && list) {
      void tick().then(() => list?.scrollTo({ top: list.scrollHeight }));
    }
  });

  function onscroll() {
    if (!list) return;
    const atBottom = list.scrollHeight - list.scrollTop - list.clientHeight < 40;
    if (follow !== atBottom) follow = atBottom;
  }

  async function exportLog() {
    message = null;
    try {
      const saved = await api.exportLogs();
      if (saved) message = { text: "Log saved.", tone: "ok" };
    } catch (e) {
      message = { text: errorText(e), tone: "error" };
    }
  }
</script>

<h1>Log</h1>

<div class="row controls">
  <label class="grow">
    <span class="sr">Level</span>
    <select bind:value={minimum}>
      {#each levels as level (level)}
        <option value={level}>{level} and above</option>
      {/each}
    </select>
  </label>
  <label class="follow"><input type="checkbox" bind:checked={follow} /> Auto-scroll</label>
  <button onclick={exportLog}>Save</button>
</div>
<p class="small muted">
  Shows what reaches the app's log. The server's own detail is set by the log level in Settings.
</p>
{#if message}
  <div class="notice {message.tone}">{message.text}</div>
{/if}

<div class="log card" bind:this={list} {onscroll}>
  {#each visible as line (line.seq)}
    <div class="line {line.level}">
      <span class="time">{formatTime(line.time)}</span>
      <span class="level">{line.level}</span>
      <span class="msg">{line.message}</span>
    </div>
  {:else}
    <p class="muted small">Nothing logged yet.</p>
  {/each}
</div>

<style>
  .controls {
    margin-bottom: 0.4rem;
  }
  .follow {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.9rem;
  }
  .follow input {
    accent-color: var(--accent);
    width: 1.1rem;
    height: 1.1rem;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
  .log {
    height: calc(100vh - 17rem);
    min-height: 240px;
    overflow-y: auto;
    padding: 0.5rem 0.6rem;
    font-family: var(--mono);
    font-size: 0.75rem;
    line-height: 1.4;
  }
  .line {
    padding: 0.15rem 0;
    border-bottom: 1px solid var(--surface-2);
    overflow-wrap: anywhere;
  }
  .time {
    color: var(--muted);
    margin-right: 0.35rem;
  }
  .level {
    font-weight: 700;
    text-transform: uppercase;
    margin-right: 0.35rem;
    color: var(--muted);
  }
  .line.error .level,
  .line.error .msg {
    color: var(--danger);
  }
  .line.warn .level {
    color: var(--warn);
  }
</style>
