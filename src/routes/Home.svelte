<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorText } from "../lib/api";
  import { ago, app, formatTime } from "../lib/state.svelte";

  let { onsetup }: { onsetup: () => void } = $props();

  let error = $state<string | null>(null);
  let busy = $state(false);
  let now = $state(Date.now());

  onMount(() => {
    void app.refreshGame();
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });

  const server = $derived(app.server);
  const running = $derived(server.state === "running");
  const transitioning = $derived(server.state === "starting" || server.state === "stopping");
  const ready = $derived(app.setup?.step === "done");
  const x86 = $derived(app.setup?.records.patch?.abis.includes("x86") ?? false);

  async function toggle() {
    busy = true;
    error = null;
    try {
      if (running) await api.serverStop();
      else await api.serverStart();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function openGame() {
    error = null;
    try {
      await api.launchGame();
    } catch (e) {
      error = errorText(e);
    }
  }

  const gameText: Record<string, { label: string; tone: string; detail: string }> = {
    patched: { label: "Patched", tone: "ok", detail: "Installed and patched by this app." },
    original: {
      label: "Original",
      tone: "warn",
      detail: "The original game is installed. It does not connect to this server; run setup to replace it.",
    },
    missing: { label: "Not installed", tone: "warn", detail: "Hay Day is not installed. Run the setup to install it." },
    foreign: {
      label: "Other build",
      tone: "warn",
      detail: "A Hay Day signed with another key is installed. It may not connect to this server.",
    },
  };

  function stateLabel(): string {
    switch (server.state) {
      case "running":
        return "Listening";
      case "starting":
        return "Starting…";
      case "stopping":
        return "Stopping…";
      case "failed":
        return "Failed";
      default:
        return "Stopped";
    }
  }
</script>

<h1>Home</h1>

{#if app.armv7Only}
  <div class="notice warn">
    Patching Hay Day for ARMv7 (32-bit ARM) does not work yet, so setup cannot be completed on this device.
  </div>
{:else if !ready}
  <div class="notice warn">
    Setup is not finished. <button class="link" onclick={onsetup}>Continue setup</button>
  </div>
{/if}

<section class="card center">
  <button
    class="play"
    class:on={running}
    onclick={toggle}
    disabled={busy || transitioning || (!running && !ready)}
    aria-label={running ? "Stop the server" : "Start the server"}
  >
    <span class="icon" aria-hidden="true">{running ? "■" : "▶"}</span>
    <span>{running ? "Stop" : "Play"}</span>
  </button>
  <p class="state">
    <span class="badge" class:ok={running} class:error={server.state === "failed"}>{stateLabel()}</span>
  </p>
  {#if server.state === "running"}
    <dl class="facts">
      <dt>Game</dt>
      <dd class="mono">{server.game}</dd>
      <dt>Bootstrap</dt>
      <dd class="mono">{server.http}</dd>
      <dt>Since</dt>
      <dd>{formatTime(server.since)}</dd>
      <dt>Connections</dt>
      <dd>
        {server.connections ?? 0}{#if server.connections}
          <span class="badge ok">Game connected</span>{/if}
      </dd>
      <dt>Last activity</dt>
      <dd>{server.lastActivity ? ago(server.lastActivity, now) : "none yet"}</dd>
      {#if server.idleStopIn !== null}
        <dt>Auto-stop</dt>
        <dd>in {Math.ceil(server.idleStopIn / 60)} min without a game connection</dd>
      {/if}
    </dl>
    {#if app.game?.status === "patched"}
      <button class="open" onclick={openGame}>Open Hay Day</button>
    {/if}
  {:else if server.state === "stopped" && server.reason}
    <div class="notice info small">{server.reason}</div>
  {:else if server.state === "failed"}
    <div class="notice error small">{server.message}</div>
  {/if}
  {#if error && server.state !== "failed"}
    <div class="notice error small">{error}</div>
  {/if}
</section>

<section class="card">
  <h2>Game</h2>
  {#if app.game}
    {@const g = gameText[app.game.status]}
    <p><span class="badge {g.tone}">{g.label}</span> {#if app.game.versionName}<span class="small muted"
          >version {app.game.versionName}</span
        >{/if}</p>
    <p class="small">{g.detail}</p>
  {:else if app.gameError}
    <p class="small muted">{app.gameError}</p>
  {:else}
    <p class="small muted">Checking…</p>
  {/if}
  {#if x86}
    <div class="notice info small">
      The x86 build of the game sometimes crashes on start-up. Just open it again.
    </div>
  {/if}
</section>

<style>
  .center {
    text-align: center;
  }
  .play {
    width: 168px;
    height: 168px;
    border-radius: 50%;
    border: none;
    margin: 0.5rem auto 0.8rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.25rem;
    font-size: 1.35rem;
    background: var(--accent);
    color: var(--on-accent);
    box-shadow: 0 8px 24px rgb(15 118 110 / 25%);
    transition: transform 80ms ease;
  }
  .play:active:not(:disabled) {
    transform: scale(0.97);
  }
  .play.on {
    background: var(--danger);
    color: #fff;
    box-shadow: 0 8px 24px rgb(180 35 24 / 25%);
  }
  .icon {
    font-size: 2.4rem;
    line-height: 1;
  }
  .state {
    margin-bottom: 0.8rem;
  }
  .facts {
    text-align: left;
  }
  .open {
    margin-top: 0.9rem;
    width: 100%;
  }
</style>
