<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorText, failureText, type GameStatus } from "../lib/api";
  import FarmPanel from "../lib/components/FarmPanel.svelte";
  import { storageApi, type SnapshotInfo } from "../lib/storage";
  import { ago, app, formatDate, formatTime } from "../lib/state.svelte";
  import { t } from "../lib/i18n/index.svelte";
  import Rich from "../lib/components/Rich.svelte";

  let { onsetup }: { onsetup: () => void } = $props();

  let error = $state<string | null>(null);
  let busy = $state(false);
  let now = $state(Date.now());
  let snapshot = $state<SnapshotInfo | null>(null);
  let snapshotError = $state<string | null>(null);
  let snapshotLoaded = $state(false);
  let snapshotRequest: Promise<void> | null = null;
  let snapshotRefreshPending = false;
  let previousServerState = app.server.state;

  onMount(() => {
    void app.refreshGame();
    void loadSnapshot();
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });

  function loadSnapshot(): Promise<void> {
    if (snapshotRequest) {
      snapshotRefreshPending = true;
      return snapshotRequest;
    }
    snapshotRequest = (async () => {
      do {
        snapshotRefreshPending = false;
        const [latestResult, statusResult] = await Promise.allSettled([
          storageApi.snapshotLatest(),
          storageApi.snapshotStatus(),
        ]);
        if (latestResult.status === "fulfilled") snapshot = latestResult.value;
        else snapshot = null;
        if (statusResult.status === "fulfilled") {
          snapshotError = statusResult.value.lastError;
        } else {
          snapshotError = errorText(statusResult.reason);
        }
        if (latestResult.status === "rejected" && !snapshotError) {
          snapshotError = errorText(latestResult.reason);
        }
        snapshotLoaded = true;
      } while (snapshotRefreshPending);
    })().finally(() => { snapshotRequest = null; });
    return snapshotRequest;
  }

  $effect(() => {
    const current = app.server.state;
    if (previousServerState !== "stopped" && current === "stopped") void loadSnapshot();
    previousServerState = current;
  });

  const server = $derived(app.server);
  const running = $derived(server.state === "running");
  const transitioning = $derived(server.state === "starting" || server.state === "stopping");
  const ready = $derived(app.setup?.step === "done");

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

  const details = {
    patched: "home.patchedDetail",
    original: "home.originalDetail",
    missing: "home.missingDetail",
    foreign: "home.foreignDetail",
  } as const satisfies Record<GameStatus, string>;
</script>

<h1>{t("app.home")}</h1>

{#if !ready}
  <div class="notice warn">
    <Rich key="home.setupUnfinished" onlink={onsetup} />
  </div>
{/if}

<section class="card center">
  <button
    class={["play", { on: running }]}
    onclick={toggle}
    disabled={busy || transitioning || (!running && !ready)}
    aria-label={running ? t("home.stop") : t("home.start")}
  >
    <span class="icon" aria-hidden="true">{running ? "■" : "▶"}</span>
    <span>{running ? t("home.stopButton") : t("home.playButton")}</span>
  </button>
  <p class="state">
    <span class={["badge", { ok: running, error: server.state === "failed" }]}>{t(`home.state.${server.state}`)}</span>
    {#if app.info?.versions.server}<span class="version">{t("farm.serverVersion", { version: app.info.versions.server })}</span>{/if}
  </p>
  {#if server.state === "running"}
    <dl class="facts">
      <dt>{t("home.game")}</dt>
      <dd class="mono">{server.game}</dd>
      <dt>{t("home.bootstrap")}</dt>
      <dd class="mono">{server.http}</dd>
      <dt>{t("home.since")}</dt>
      <dd>{formatTime(server.since)}</dd>
      <dt>{t("home.connections")}</dt>
      <dd>
        {server.connections ?? 0}{#if server.connections}
          <span class="badge ok">{t("home.gameConnected")}</span>{/if}
      </dd>
      <dt>{t("home.lastActivity")}</dt>
      <dd>{server.lastActivity ? ago(server.lastActivity, now) : t("home.noActivity")}</dd>
      {#if server.idleStopIn !== null}
        <dt>{t("home.autoStop")}</dt>
        <dd>{t("home.autoStopIn", { minutes: Math.ceil(server.idleStopIn / 60) })}</dd>
      {/if}
    </dl>
    {#if app.game?.status === "patched"}
      <button class="open" onclick={openGame}>{t("home.openGame")}</button>
    {/if}
  {:else if server.state === "stopped" && server.idleMinutes !== null}
    <div class="notice info small">{t("home.idleStopped", { minutes: server.idleMinutes })}</div>
  {:else if server.state === "failed"}
    <div class="notice error small">{failureText(server.error)}</div>
  {/if}
  {#if error && server.state !== "failed"}
    <div class="notice error small">{error}</div>
  {/if}
  <div class="snapshot">
    <span>{t("farm.snapshot")}</span>
    {#if snapshot}<strong>{formatDate(snapshot.created)}</strong>
    {:else if snapshotLoaded && !snapshotError}<span class="muted">{t("farm.noSnapshot")}</span>
    {:else if !snapshotLoaded}<span class="muted">{t("common.checking")}</span>{/if}
    {#if snapshotError}<span class="muted">{t("farm.snapshotError", { error: snapshotError })}</span>{/if}
  </div>
</section>

<FarmPanel compact />

<section class="card">
  <h2>{t("home.game")}</h2>
  {#if app.game}
    {const status = $derived(app.game.status)}
    <p><span class="badge {status === "patched" ? "ok" : "warn"}">{t(`home.${status}`)}</span> {#if app.game.versionName}<span class="small muted"
          >{t("home.version", { version: app.game.versionName })}</span
        >{/if}</p>
    <p class="small">{t(details[status])}</p>
  {:else if app.gameError}
    <p class="small muted">{app.gameError}</p>
  {:else}
    <p class="small muted">{t("common.checking")}</p>
  {/if}
</section>

<style>
  .center {
    text-align: center;
  }
  .play {
    width: clamp(112px, 36vw, 144px);
    height: clamp(112px, 36vw, 144px);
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
  .version { display: inline-block; margin-inline-start: .4rem; color: var(--muted); font-size: .78rem; }
  .snapshot { display: flex; justify-content: space-between; align-items: baseline; gap: .75rem; border-top: 1px solid var(--border); margin-top: .9rem; padding-top: .65rem; text-align: start; font-size: .82rem; }
  .snapshot strong, .snapshot .muted { overflow-wrap: anywhere; text-align: end; }
  .facts {
    text-align: start;
  }
  .open {
    margin-top: 0.9rem;
    width: 100%;
  }
</style>
