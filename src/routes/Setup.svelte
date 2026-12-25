<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api, errorText, type ApkVerdict, type InstallOutcome, type Step } from "../lib/api";
  import { app, formatBytes, formatDate } from "../lib/state.svelte";
  import ProgressView from "../lib/components/ProgressView.svelte";
  import InstallModal from "../lib/components/InstallModal.svelte";
  import PermissionScreen from "../lib/components/mock/PermissionScreen.svelte";
  import ApkMirrorScreen from "../lib/components/mock/ApkMirrorScreen.svelte";
  import { detectSkin } from "../lib/skin";
  import { detectBrowser } from "../lib/browser";
  import Icon from "../lib/components/Icon.svelte";

  let { ondone, onsettings }: { ondone: () => void; onsettings: () => void } = $props();

  let running = $state<Step | null>(null);
  let error = $state<string | null>(null);
  let verdict = $state<ApkVerdict | null>(null);
  let install = $state<InstallOutcome | null>(null);

  const setup = $derived(app.setup);
  const step = $derived(setup?.step ?? "pick");
  // "permission" is not a saved step: it is Android's own switch, read live.
  type UiStep = Step | "permission";
  const order: UiStep[] = ["pick", "resources", "patch", "permission", "install"];
  const titles: Record<UiStep, string> = {
    pick: "Pick the Hay Day APK",
    resources: "Generate the server's resources",
    patch: "Patch the game",
    permission: "Allow installs from hd-mobile",
    install: "Install the patched game",
    done: "Done",
  };

  let canInstall = $state<boolean | null>(null);
  async function refreshPermission() {
    try {
      canInstall = await api.installPermission();
    } catch {
      canInstall = null;
    }
  }

  const skin = $derived(detectSkin(app.info?.device));
  const browser = $derived(detectBrowser(app.info?.device));
  // The permission step is hidden until its state is known.
  const steps = $derived(order.filter((s) => s !== "permission" || canInstall !== null));

  function stepState(s: UiStep): "done" | "current" | "todo" {
    if (step === "done") return "done";
    const waiting = step === "install" && canInstall === false;
    if (s === "permission") {
      if (waiting) return "current";
      return canInstall ? "done" : "todo";
    }
    if (s === "install" && waiting) return "todo";
    const current = order.indexOf(step);
    const index = order.indexOf(s);
    if (index === current) return "current";
    return recorded(s) ? "done" : "todo";
  }

  function recorded(s: UiStep): boolean {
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
  let confirming = $state(false);
  const installGame = () => {
    confirming = false;
    return run("install", async () => {
      install = await api.installGame();
      if (install.kind === "installed") ondone();
      if (install.kind === "needsPermission") {
        install = null;
        await refreshPermission();
      }
    }).then(showOutcome);
  };

  // The outcome appears at the bottom of the page: bring it into view.
  async function showOutcome() {
    await tick();
    document.getElementById("install-outcome")?.scrollIntoView({ behavior: "smooth", block: "center" });
  }

  // Back from the permission screen or the uninstall dialog, the advice
  // shown before may no longer apply; tapping Install checks again.
  onMount(() => {
    void refreshPermission();
    const onVisible = () => {
      if (document.visibilityState !== "visible") return;
      void refreshPermission();
      if (running === null && install?.kind !== "failed") {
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

  const downloads = [
    {
      abi: "arm64-v8a",
      label: "ARM64",
      note: "almost every phone",
      url: "https://www.apkmirror.com/apk/supercell/hay-day/hay-day-1_43_150-release/hay-day-1_43_150-2-android-apk-download/",
    },
    {
      abi: "x86",
      label: "x86",
      note: "x86 emulators",
      url: "https://www.apkmirror.com/apk/supercell/hay-day/hay-day-1_43_150-release/hay-day-1_43_150-3-android-apk-download/",
    },
    // Last, so that it is only suggested where nothing else runs. No page of
    // its own here: the release page lists the variants.
    {
      abi: "armeabi-v7a",
      label: "ARMv7",
      note: "32-bit ARM",
      url: "https://www.apkmirror.com/apk/supercell/hay-day/hay-day-1_43_150-release/",
    },
  ];
  const pickedArmv7 = $derived(setup?.records.apk?.abis.includes("armeabi-v7a") ?? false);
  const deviceAbis = $derived(app.info?.deviceAbis ?? []);
  // The download that fits this device, or none if it cannot tell.
  const suggested = $derived(downloads.find((d) => deviceAbis.includes(d.abi))?.abi ?? null);
  let chosenAbi = $state<string | null>(null);
  const variant = $derived(downloads.find((d) => d.abi === (chosenAbi ?? suggested)) ?? downloads[0]);

  async function openLink(url: string) {
    try {
      await api.openUrl(url);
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

{#if step === "pick" && !setup?.records.install}
  <div class="notice info small">
    Reinstalled this app? <button class="link" onclick={onsettings}>Restore a backup first</button> so the game
    keeps its signing key and your farm.
  </div>
{/if}

{#if app.armv7Only}
  <div class="notice warn">
    <strong>This device is 32-bit ARM (ARMv7).</strong> You can pick the APK and generate the server's resources, but
    patching Hay Day for ARMv7 does not work yet, so setup cannot be completed.
  </div>
{/if}

{#if error}
  <div class="notice error">{error}</div>
{/if}

{#each steps as s, i (s)}
  {@const st = stepState(s)}
  <section class="card step" class:current={st === "current"} class:done={st === "done"}>
    <div class="head">
      <span class="num" aria-hidden="true">
        {#if running === s}<span class="spinner"></span>{:else}{st === "done" ? "✓" : i + 1}{/if}
      </span>
      <h2 class="grow">{titles[s]}</h2>
    </div>

    {#if s === "pick"}
      {#if st === "current"}
        <p class="small">
          You need the single APK of <strong>Hay Day 1.43.150 (build 1598)</strong> from APKMirror. Split APKs
          (.apks, .xapk) do not work.
        </p>
        <p class="small">
          {#if variant.abi === "armeabi-v7a"}On the page, open the <strong>arm-v7a</strong> variant.{/if}
          On the page, scroll down to <strong>Download APK</strong>.
          {#if browser.flow !== "brave"}If an ad covers the page, tap <strong>Close</strong> in its corner.{/if}
          {#if browser.flow === "samsung"}
            Samsung Internet warns about APK files: tap <strong>Download</strong>.
          {:else if browser.flow === "firefox"}
            Firefox asks to confirm: tap <strong>Download</strong>.
          {:else if browser.flow === "other"}
            If {browser.name} asks to confirm, tap <strong>Download</strong>.
          {:else}
            {browser.name} asks where to save it: tap <strong>Download</strong>.
          {/if}
          Ignore "a more recent upload": only 1.43.150 works.
        </p>
        <div class="illustration">
          <ApkMirrorScreen {skin} abi={variant.abi} browser={browser.flow} />
        </div>
        <button class="primary wide" onclick={() => openLink(variant.url)}>
          <Icon name="download" size={20} /> Download from APKMirror
        </button>
        <div class="variants small" role="radiogroup" aria-label="APK variant">
          <span class="muted">Variant</span>
          {#each downloads as d (d.abi)}
            <button
              class="chip"
              class:selected={variant.abi === d.abi}
              role="radio"
              aria-checked={variant.abi === d.abi}
              onclick={() => (chosenAbi = d.abi)}
            >
              {d.label}{#if suggested === d.abi}&nbsp;· this device{/if}
            </button>
          {/each}
        </div>
        {#if variant.abi === "armeabi-v7a" && !app.armv7Only}
          <div class="notice warn small">
            Patching ARMv7 does not work yet. This device can use another variant.
          </div>
        {/if}
        <p class="small muted then">Once it has downloaded, pick the file:</p>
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
        {:else if verdict.kind === "armv7"}
          <div class="notice error">
            This is the ARMv7 (32-bit ARM) APK. Patching it does not work yet. Pick the APK marked “this device” instead.
          </div>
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
      {#if st === "current" && pickedArmv7}
        <div class="notice warn small">Patching ARMv7 does not work yet. Setup stops here for now.</div>
      {:else if st === "current"}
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
    {:else if s === "permission"}
      {#if st === "current"}
        <p class="small">
          {#if skin === "legacy"}
            Android opens <strong>Settings › Security</strong>. Turn on <strong>Unknown sources</strong>, tap
            <strong>OK</strong> on the warning, then press <strong>Back</strong>.
          {:else}
            Android opens <strong>Install unknown apps</strong> for hd-mobile. Turn on
            <strong>Allow from this source</strong>, then press <strong>Back</strong>.
          {/if}
          {#if skin === "samsung"}
            If the switch is greyed out, turn off <strong>Auto Blocker</strong> first (Settings › Security and
            privacy › Auto Blocker).
          {:else if skin === "xiaomi"}
            If a warning appears, confirm it.
          {/if}
        </p>
        <div class="illustration">
          <PermissionScreen {skin} />
        </div>
        <button class="primary" onclick={permission}>Open the permission screen</button>
      {:else if st === "done"}
        <p class="small muted">Allowed.</p>
      {/if}
    {:else if s === "install"}
      {#if st === "current"}
        <p class="small">Android asks you to confirm, and Google Play Protect may step in. The app shows you what to tap first.</p>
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
        {:else if install?.kind === "cancelled"}
          <div class="notice info">The install was cancelled.</div>
        {:else if install?.kind === "failed"}
          <div class="notice error">{install.message}</div>
        {/if}
        <div class="row">
          <button class="primary" onclick={() => (confirming = true)} disabled={running !== null}>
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

    {#if st === "done" && running === null && s !== "permission"}
      <div class="redo">
        <button class="link small" onclick={() => redo(s as Step)}>Redo this step</button>
      </div>
    {/if}
  </section>
{/each}

<InstallModal open={confirming} {skin} oncontinue={installGame} oncancel={() => (confirming = false)} />

{#if step === "done"}
  <div class="notice ok">
    Setup is complete. <button class="link" onclick={ondone}>Go to Home</button>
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

  .num {
    position: relative;
  }
  .spinner {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2.5px solid currentColor;
    border-right-color: transparent;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .spinner {
      animation-duration: 2.4s;
    }
  }

  .illustration {
    margin: 0.9rem 0 1.1rem;
  }
  .wide {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.5rem;
  }
  .variants {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
    margin: 0.6rem 0 0.2rem;
  }
  .chip {
    padding: 0.2rem 0.7rem;
    border-radius: 999px;
    font-size: 0.8rem;
    font-weight: 500;
  }
  .chip.selected {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--text);
  }
  .then {
    margin: 1rem 0 0.4rem;
  }
</style>
