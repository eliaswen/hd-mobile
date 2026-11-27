<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api, errorText, type ApkVerdict, type InstallOutcome, type Step } from "../lib/api";
  import { app, formatBytes, formatDate } from "../lib/state.svelte";
  import ProgressView from "../lib/components/ProgressView.svelte";

  let { ondone, onsettings }: { ondone: () => void; onsettings: () => void } = $props();

  let running = $state<Step | null>(null);
  let error = $state<string | null>(null);
  let verdict = $state<ApkVerdict | null>(null);
  let install = $state<InstallOutcome | null>(null);

  const setup = $derived(app.setup);
  const step = $derived(setup?.step ?? "pick");
  const order: Step[] = ["pick", "resources", "patch", "install"];
  const titles: Record<Step, string> = {
    pick: "Pick the Hay Day APK",
    resources: "Generate the server's resources",
    patch: "Patch the game",
    install: "Install the patched game",
    done: "Done",
  };

  function stepState(s: Step): "done" | "current" | "todo" {
    if (step === "done") return "done";
    const current = order.indexOf(step);
    const index = order.indexOf(s);
    if (index === current) return "current";
    return recorded(s) ? "done" : "todo";
  }

  function recorded(s: Step): boolean {
    const r = setup?.records;
    if (!r) return false;
    if (s === "pick") return r.apk !== null && (setup?.files.pickedApk ?? false);
    if (s === "resources") return r.resources !== null && (setup?.files.resources ?? false);
    if (s === "patch") return r.patch !== null;
    if (s === "install") return r.install !== null;
    return false;
  }

  async function run(s: Step, action: () => Promise<void>) {
    running = s;
    error = null;
    app.clearProgress();
    try {
      await action();
    } catch (e) {
      error = errorText(e);
    } finally {
      running = null;
      await app.refresh();
    }
  }

  const pick = () =>
    run("pick", async () => {
      verdict = null;
      const outcome = await api.pickApk();
      if (outcome.kind === "checked") verdict = outcome.verdict;
    });
  const resources = () => run("resources", async () => void (await api.runResources()));
  const patch = () =>
    run("patch", async () => {
      install = null;
      await api.runPatch();
    });
  const installGame = () =>
    run("install", async () => {
      install = await api.installGame();
      if (install.kind === "installed") ondone();
    }).then(showOutcome);

  // The outcome appears at the bottom of the page: bring it into view.
  async function showOutcome() {
    await tick();
    document.getElementById("install-outcome")?.scrollIntoView({ behavior: "smooth", block: "center" });
  }

  // Back from the permission screen or the uninstall dialog, the advice
  // shown before may no longer apply; tapping Install checks again.
  onMount(() => {
    const onVisible = () => {
      if (document.visibilityState === "visible" && running === null && install?.kind !== "failed") {
        install = null;
      }
    };
    document.addEventListener("visibilitychange", onVisible);
    return () => document.removeEventListener("visibilitychange", onVisible);
  });

  async function redo(s: Step) {
    error = null;
    verdict = null;
    install = null;
    try {
      app.setup = await api.redoStep(s);
    } catch (e) {
      error = errorText(e);
    }
  }

  async function uninstall() {
    try {
      await api.requestUninstall();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function permission() {
    try {
      await api.openInstallPermission();
    } catch (e) {
      error = errorText(e);
    }
  }

  const gameNames: Record<string, string> = {
    original: "the original Hay Day from Supercell",
    foreign: "a Hay Day signed with another key (for example patched on a computer)",
  };
</script>

<h1>Setup</h1>
<p class="muted small">
  Each step is remembered, so you can leave the app and come back. You supply the APK; the app never
  downloads the game.
</p>

{#if step === "pick" && !setup?.records.install}
  <div class="notice info small">
    Reinstalled this app? <button class="link" onclick={onsettings}>Restore a backup first</button> so the game
    keeps its signing key and your farm.
  </div>
{/if}

{#if error}
  <div class="notice error">{error}</div>
{/if}

{#each order as s, i (s)}
  {@const st = stepState(s)}
  <section class="card step" class:current={st === "current"} class:done={st === "done"}>
    <div class="head">
      <span class="num" aria-hidden="true">{st === "done" ? "✓" : i + 1}</span>
      <h2 class="grow">{titles[s]}</h2>
    </div>

    {#if s === "pick"}
      {#if st === "current"}
        <p class="small">
          Pick the single APK of <strong>Hay Day 1.43.150 (build 1598)</strong>. Split APKs (.apks, .xapk) are not
          supported.
        </p>
        <button class="primary" onclick={pick} disabled={running !== null}>
          {running === "pick" ? "Working…" : "Choose APK"}
        </button>
        <ProgressView task="copy" />
      {:else if setup?.records.apk}
        <p class="small muted">
          {setup.records.apk.fileName} · {formatBytes(setup.records.apk.size)} · {setup.records.apk.abis.join(", ")}
        </p>
      {:else if st === "done"}
        <p class="small muted">The APK was deleted from the cache after setup.</p>
      {/if}
      {#if verdict}
        {#if verdict.kind === "supported"}
          <div class="notice ok">Supported Hay Day build for {verdict.abis.join(", ")}.</div>
        {:else if verdict.kind === "notHayDay"}
          <div class="notice error">This is not a Hay Day APK: {verdict.reason}</div>
        {:else if verdict.kind === "unsupported"}
          <div class="notice error">
            This Hay Day version or build is not supported. Only 1.43.150 (build 1598) works.
            <div class="small mono">{verdict.libraries.join(", ")}</div>
          </div>
        {:else}
          <div class="notice error">
            This APK has no game library for this device. It has {verdict.apkAbis.join(", ")}; this device runs
            {verdict.deviceAbis.join(", ")}.
          </div>
        {/if}
      {/if}
    {:else if s === "resources"}
      {#if st === "current"}
        <p class="small">Reads the game's data tables out of the APK for the server. This takes a minute.</p>
        {#if setup?.serverRunning}
          <div class="notice warn small">Stop the server first.</div>
        {/if}
        <button class="primary" onclick={resources} disabled={running !== null || setup?.serverRunning}>
          {running === "resources" ? "Generating…" : "Generate resources"}
        </button>
        <ProgressView task="resources" />
      {:else if setup?.records.resources}
        <p class="small muted">
          {setup.records.resources.files} files · hd-dumper {setup.records.resources.dumperVersion} ·
          {formatDate(setup.records.resources.at)}
        </p>
      {/if}
    {:else if s === "patch"}
      {#if st === "current"}
        <p class="small">
          Points the game at the server on this phone (127.0.0.1, port 9339) and signs it with this app's own key.
        </p>
        <button class="primary" onclick={patch} disabled={running !== null}>
          {running === "patch" ? "Patching…" : "Patch"}
        </button>
        <ProgressView task="patch" />
      {:else if setup?.records.patch}
        <p class="small muted">
          hd-patcher {setup.records.patch.patcherVersion} · {formatDate(setup.records.patch.at)}
        </p>
        <p class="small muted mono">cert {setup.records.patch.certificateSha256.slice(0, 16)}…</p>
      {/if}
    {:else if s === "install"}
      {#if st === "current"}
        <p class="small">
          Android asks you to confirm. If an earlier patched build is installed, this installs as an update and keeps
          your game data.
        </p>
        <p class="small muted">
          On Android 14 and newer, Google Play Protect may say the game is "built for an older version of Android" and
          block it. That is about the game's age, not the patch: open <strong>More details</strong> and choose
          <strong>Install anyway</strong>.
        </p>
        <div id="install-outcome"></div>
        {#if install?.kind === "needsUninstall"}
          <div class="notice warn">
            <p>
              The installed game is {gameNames[install.status]}. Android only updates an app with the same signing key,
              so it has to be uninstalled first.
            </p>
            <p><strong>Its local data is deleted with it.</strong> Nothing is uninstalled without your confirmation.</p>
            <button class="danger" onclick={uninstall}>Open the uninstall dialog</button>
          </div>
        {:else if install?.kind === "needsPermission"}
          <div class="notice warn">
            <p>
              Android needs your permission for this app to install apps. Turn on <strong>Allow from this source</strong
              >, come back, and tap Install again.
            </p>
            <button onclick={permission}>Open the permission screen</button>
          </div>
        {:else if install?.kind === "cancelled"}
          <div class="notice info">The install was cancelled.</div>
        {:else if install?.kind === "failed"}
          <div class="notice error">{install.message}</div>
        {/if}
        <div class="row">
          <button class="primary" onclick={installGame} disabled={running !== null}>
            {running === "install" ? "Waiting for Android…" : "Install"}
          </button>
          {#if running === "install"}
            <button onclick={() => api.cancelInstall()}>Stop waiting</button>
          {/if}
        </div>
      {:else if setup?.records.install}
        <p class="small muted">Installed {formatDate(setup.records.install.at)}</p>
      {/if}
    {/if}

    {#if st === "done" && running === null}
      <div class="redo">
        <button class="link small" onclick={() => redo(s)}>Redo this step</button>
      </div>
    {/if}
  </section>
{/each}

{#if step === "done"}
  <div class="notice ok">
    Setup is complete. Start the server on the Home tab, then open Hay Day yourself.
  </div>
{/if}

<style>
  .step {
    opacity: 0.75;
  }
  .step.current,
  .step.done {
    opacity: 1;
  }
  .step.current {
    border-color: var(--accent);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    margin-bottom: 0.4rem;
  }
  .head h2 {
    margin: 0;
  }
  .num {
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-weight: 700;
    font-size: 0.85rem;
    background: var(--surface-2);
    color: var(--muted);
  }
  .current .num {
    background: var(--accent);
    color: var(--on-accent);
  }
  .done .num {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .redo {
    text-align: right;
  }
</style>
