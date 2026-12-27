<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api, errorText, failureText, type ApkVerdict, type InstallOutcome, type Step } from "../lib/api";
  import { app, formatBytes, formatDate } from "../lib/state.svelte";
  import ProgressView from "../lib/components/ProgressView.svelte";
  import InstallModal from "../lib/components/InstallModal.svelte";
  import PermissionScreen from "../lib/components/mock/PermissionScreen.svelte";
  import ApkMirrorScreen from "../lib/components/mock/ApkMirrorScreen.svelte";
  import { detectSkin } from "../lib/skin";
  import { detectBrowser } from "../lib/browser";
  import { t } from "../lib/i18n/index.svelte";
  import Rich from "../lib/components/Rich.svelte";
  import Icon from "../lib/components/Icon.svelte";

  let { ondone, onsettings }: { ondone: () => void; onsettings: () => void } = $props();

  let running = $state<Step | null>(null);
  let error = $state<string | null>(null);
  let verdict = $state<ApkVerdict | null>(null);
  let install = $state<InstallOutcome | null>(null);

  const setup = $derived(app.setup);
  const step = $derived(setup?.step ?? "pick");
  // Made by another version of the app: these steps have to run again.
  const outdated = $derived(setup?.outdated ?? { resources: false, patch: false });
  // "permission" is not a saved step: it is Android's own switch, read live.
  type UiStep = Step | "permission";
  const order: Exclude<UiStep, "done">[] = ["pick", "resources", "patch", "permission", "install"];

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
    const current = order.findIndex((o) => o === step);
    const index = order.findIndex((o) => o === s);
    if (index === current) return "current";
    return recorded(s) ? "done" : "todo";
  }

  function recorded(s: UiStep): boolean {
    const r = setup?.records;
    if (!r) return false;
    if (s === "pick") return r.apk !== null && (setup?.files.pickedApk ?? false);
    if (s === "resources") return r.resources !== null && !outdated.resources && (setup?.files.resources ?? false);
    if (s === "patch") return r.patch !== null && !outdated.patch;
    if (s === "install") return r.install !== null && !outdated.patch;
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
      url: "https://www.apkmirror.com/apk/supercell/hay-day/hay-day-1_43_150-release/hay-day-1_43_150-2-android-apk-download/",
    },
    {
      abi: "x86",
      label: "x86",
      url: "https://www.apkmirror.com/apk/supercell/hay-day/hay-day-1_43_150-release/hay-day-1_43_150-3-android-apk-download/",
    },
    // Last, so that it is only suggested where nothing else runs. No page of
    // its own here: the release page lists the variants.
    {
      abi: "armeabi-v7a",
      label: "ARMv7",
      url: "https://www.apkmirror.com/apk/supercell/hay-day/hay-day-1_43_150-release/",
    },
  ];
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
</script>

<h1>{t("app.setup")}</h1>

{#if step === "pick" && !setup?.records.install}
  <div class="notice info small">
    
    <Rich key="setup.restoreFirst" onlink={onsettings} />
  
  </div>
{/if}

{#if outdated.resources || outdated.patch}
  <div class="notice warn">
    <p>{t("setup.updated")}</p>
    {#if outdated.patch}
      <p class="small">
        {setup?.records.patch?.package === "com.supercell.hayday" ? t("setup.repatchSeparate") : t("setup.repatchUpdate")}
      </p>
    {/if}
  </div>
{/if}

{#if app.armv7Only}
  <div class="notice warn">
    <Rich key="setup.armv7" />
  </div>
{/if}

{#if error}
  <div class="notice error">{error}</div>
{/if}

{#each steps as s, i (s)}
  {const st = $derived(stepState(s))}
  <section class={["card step", { current: st === "current", done: st === "done" }]}>
    <div class="head">
      <span class="num" aria-hidden="true">
        {#if running === s}<span class="spinner"></span>{:else}{st === "done" ? "✓" : i + 1}{/if}
      </span>
      <h2 class="grow">{t(`setup.step.${s}`)}</h2>
    </div>

    {#if s === "pick"}
      {#if st === "current"}
        <p class="small">
          <Rich key="setup.pick.need" />
        </p>
        <p class="small">
          {#if variant.abi === "armeabi-v7a"}<Rich key="setup.pick.armv7Variant" />{/if}
          <Rich key="setup.pick.scroll" />
          {#if browser.flow !== "brave"}<Rich key="setup.pick.closeAd" />{/if}
          {#if browser.flow === "samsung"}
            <Rich key="setup.pick.samsung" />
          {:else if browser.flow === "firefox"}
            <Rich key="setup.pick.firefox" />
          {:else if browser.flow === "other"}
            <Rich key="setup.pick.otherBrowser" />
          {:else}
            <Rich key="setup.pick.chromium" params={{ browser: browser.name }} />
          {/if}
          {t("setup.pick.ignoreNewer")}
        </p>
        <div class="illustration">
          <ApkMirrorScreen {skin} abi={variant.abi} browser={browser.flow} />
        </div>
        <button class="primary wide" onclick={() => openLink(variant.url)}>
          <Icon name="download" size={20} /> {t("setup.pick.download")}
        </button>
        <div class="variants small" role="radiogroup" aria-label={t("setup.pick.variantLabel")}>
          <span class="muted">{t("setup.pick.variant")}</span>
          {#each downloads as d (d.abi)}
            <button
              class={["chip", { selected: variant.abi === d.abi }]}
              role="radio"
              aria-checked={variant.abi === d.abi}
              onclick={() => (chosenAbi = d.abi)}
            >
              {d.label}{#if suggested === d.abi}&nbsp;· {t("setup.pick.thisDevice")}{/if}
            </button>
          {/each}
        </div>
        {#if variant.abi === "armeabi-v7a" && !app.armv7Only}
          <div class="notice warn small">
            {t("setup.pick.armv7Other")}
          </div>
        {/if}
        <p class="small muted then">{t("setup.pick.then")}</p>
        <button class="primary" onclick={pick} disabled={running !== null}>
          {running === "pick" ? t("setup.pick.working") : t("setup.pick.choose")}
        </button>
        <ProgressView task="copy" />
      {:else if setup?.records.apk && setup.files.pickedApk}
        <p class="small muted">
          {setup.records.apk.fileName} · {formatBytes(setup.records.apk.size)} · {setup.records.apk.abis.join(", ")}
        </p>
      {:else if st === "done"}
        <p class="small muted">{t("setup.pick.deleted")}</p>
      {/if}
      {#if verdict}
        {#if verdict.kind === "supported"}
          <div class="notice ok">{t("setup.pick.supported", { abis: verdict.abis.join(", ") })}</div>
        {:else if verdict.kind === "notHayDay"}
          <div class="notice error">{t("setup.pick.notHayDay", { reason: verdict.reason })}</div>
        {:else if verdict.kind === "unsupported"}
          <div class="notice error">
            {t("setup.pick.unsupported")}
            <div class="small mono">{verdict.libraries.join(", ")}</div>
          </div>
        {:else}
          <div class="notice error">
            {t("setup.pick.noDeviceAbi", {
              apkAbis: verdict.apkAbis.join(", "),
              deviceAbis: verdict.deviceAbis.join(", "),
            })}
          </div>
        {/if}
      {/if}
    {:else if s === "resources"}
      {#if st === "current"}
        <p class="small">{t("setup.resources.text")}</p>
        {#if setup?.serverRunning}
          <div class="notice warn small">{t("common.stopServerFirst")}</div>
        {/if}
        <button class="primary" onclick={resources} disabled={running !== null || setup?.serverRunning}>
          {running === "resources" ? t("setup.resources.working") : t("setup.resources.button")}
        </button>
        <ProgressView task="resources" />
      {:else if setup?.records.resources}
        <p class="small muted">
          {t("setup.resources.files", { count: setup.records.resources.files })} · hd-dumper {setup.records.resources.dumperVersion} ·
          {formatDate(setup.records.resources.at)}
        </p>
      {/if}
    {:else if s === "patch"}
      {#if st === "current"}
        <p class="small">
          <Rich key="setup.patch.text" />
        </p>
        <button class="primary" onclick={patch} disabled={running !== null}>
          {running === "patch" ? t("setup.patch.working") : t("setup.patch.button")}
        </button>
        <ProgressView task="patch" />
      {:else if setup?.records.patch}
        <p class="small muted">
          hd-patcher {setup.records.patch.patcherVersion} · {formatDate(setup.records.patch.at)}
        </p>
        <p class="small muted mono">
          {t("setup.patch.certificate", { hash: setup.records.patch.certificateSha256.slice(0, 16) })}
        </p>
      {/if}
    {:else if s === "permission"}
      {#if st === "current"}
        <p class="small">
          {#if skin === "legacy"}
            <Rich key="setup.permission.legacy" />
          {:else}
            <Rich key="setup.permission.text" />
          {/if}
          {#if skin === "samsung"}
            <Rich key="setup.permission.samsung" />
          {:else if skin === "xiaomi"}
            {t("setup.permission.xiaomi")}
          {/if}
        </p>
        <div class="illustration">
          <PermissionScreen {skin} />
        </div>
        <button class="primary" onclick={permission}>{t("common.openPermission")}</button>
      {:else if st === "done"}
        <p class="small muted">{t("setup.permission.allowed")}</p>
      {/if}
    {:else if s === "install"}
      {#if st === "current"}
        <p class="small">{t("setup.install.text")}</p>
        <div id="install-outcome"></div>
        {#if install?.kind === "needsUninstall"}
          <div class="notice warn">
            <p>
              {install.status === "original" ? t("setup.install.original") : t("setup.install.foreign")}
            </p>
            <p><Rich key="setup.install.dataLoss" /></p>
            <button class="danger" onclick={uninstall}>{t("setup.install.uninstall")}</button>
          </div>
        {:else if install?.kind === "cancelled"}
          <div class="notice info">{t("setup.install.cancelled")}</div>
        {:else if install?.kind === "failed"}
          <div class="notice error">{failureText(install.error)}</div>
        {/if}
        <div class="row">
          <button class="primary" onclick={() => (confirming = true)} disabled={running !== null}>
            {running === "install" ? t("setup.install.working") : t("setup.install.button")}
          </button>
          {#if running === "install"}
            <button onclick={() => api.cancelInstall()}>{t("setup.install.stopWaiting")}</button>
          {/if}
        </div>
      {:else if setup?.records.install}
        <p class="small muted">{t("setup.install.installedAt", { date: formatDate(setup.records.install.at) })}</p>
      {/if}
    {/if}

    {#if st === "done" && running === null && s !== "permission"}
      <div class="redo">
        <button class="link small" onclick={() => redo(s as Step)}>{t("setup.redo")}</button>
      </div>
    {/if}
  </section>
{/each}

<InstallModal open={confirming} {skin} oncontinue={installGame} oncancel={() => (confirming = false)} />

{#if step === "done"}
  <div class="notice ok">
    <Rich key="setup.complete" onlink={ondone} />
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
    text-align: end;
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
