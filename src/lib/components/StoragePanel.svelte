<script lang="ts">
  import { errorText, type Storage } from "../api";
  import { app, formatBytes } from "../state.svelte";
  import { t } from "../i18n/index.svelte";
  import { storageApi, usageGroups, type StorageBreakdown } from "../storage";
  import Icon from "./Icon.svelte";

  let { current, onchanged, onbusy }: {
    current: Storage | null;
    onchanged: () => Promise<void>;
    onbusy: (busy: boolean) => void;
  } = $props();
  const cleanupActions = ["updates", "captures"] as const;
  type Action = (typeof cleanupActions)[number] | "migrate";
  let data = $state<StorageBreakdown | null>(null);
  let busy = $state(false);
  let message = $state("");
  let failed = $state(false);
  let pending = $state<Action>("updates");
  let confirmDialog: HTMLDialogElement;
  const groups = $derived(data ? usageGroups(data) : []);
  const stopped = $derived(app.server.state === "stopped" || app.server.state === "failed");
  const target = $derived(current === "file" ? "sqlite" : "file");
  const actions = $derived({
    updates: { label: t("storage.cleanup"), detail: t("storage.cleanupConfirm"), bytes: data?.updateCleanupBytes ?? 0 },
    captures: { label: t("storage.clearCaptures"), detail: t("storage.captureConfirm"), bytes: data?.capturesBytes ?? 0 },
    migrate: { label: t("storage.migrate"), detail: t("storage.migrateConfirm"), bytes: 0 },
  });

  $effect(() => {
    if (!app.updateDownloading && !app.updating) void refresh().catch(reportError);
    else if (!data) void refresh().catch(reportError);
  });
  async function refresh() {
    data = await storageApi.breakdown();
  }
  function reportError(error: unknown) {
    failed = true;
    message = errorText(error);
  }
  function allowed(action: Action) {
    if (action === "updates" && (app.updateDownloading || app.updating)) return false;
    if (busy || (action !== "updates" && !stopped)) return false;
    return action === "migrate" ? !!current : actions[action].bytes > 0;
  }
  function ask(action: Action) {
    if (!allowed(action)) return;
    pending = action;
    confirmDialog.showModal();
  }
  async function apply() {
    if (!allowed(pending)) return;
    confirmDialog.close();
    busy = true;
    onbusy(true);
    message = "";
    failed = false;
    try {
      if (pending === "migrate") {
        await storageApi.migrate(target);
        await onchanged();
        message = t("storage.migrated");
      } else {
        const bytes = pending === "captures" ? await storageApi.clearCaptures() : await storageApi.cleanup();
        message = `${t("storage.removed")} ${formatBytes(bytes)}`;
      }
      await refresh();
    } catch (e) {
      reportError(e);
    } finally {
      busy = false;
      onbusy(false);
    }
  }
</script>

<section class="card usage">
  <h2>{t("storage.title")}</h2>
  {#if data}
    <div class="total"><strong dir="ltr">{formatBytes(data.totalBytes)}</strong> {t("storage.total")}</div>
    <div class="stacked" aria-hidden="true">
      {#each groups as group (group.label)}
        <span style:width={group.share * 100 + "%"} style:background={group.color}></span>
      {/each}
    </div>
    <div class="locations">
      <span>{t("storage.files")} <bdi>{formatBytes(data.filesBytes)}</bdi></span>
      <span>{t("storage.cache")} <bdi>{formatBytes(data.cacheBytes)}</bdi></span>
    </div>
    {#each groups as group (group.label)}
      <details style:--swatch={group.color}>
        <summary>
          <span class="category">{group.label === "APK" ? "APK" : t(group.label)}</span>
          <bdi>{formatBytes(group.bytes)}</bdi>
          <span class="track" aria-hidden="true"><span style:width={group.share * 100 + "%"}></span></span>
        </summary>
        {#each group.items as item (item.label)}
          <div class="leaf"><span>{t(item.label)}</span><bdi>{formatBytes(item.bytes)}</bdi></div>
        {/each}
      </details>
    {/each}
  {:else if !message}<p>{t("common.checking")}</p>{/if}
</section>

{#if data}
  <section class="card cleanup">
    {#each cleanupActions as key (key)}
      <button class:destructive={key === "captures"} disabled={!allowed(key)} onclick={() => ask(key)}>
        <Icon name="trash" size={19} /><span>{actions[key].label}</span><bdi>{formatBytes(actions[key].bytes)}</bdi>
      </button>
    {/each}
  </section>
{/if}
{#if !stopped}<p class="muted small">{t("common.stopServerFirst")}</p>{/if}
{#if message}<p role="status" class="notice" class:error={failed} class:ok={!failed}>{message}</p>{/if}
<section class="card migration">
  <h2>{t("storage.migration")}</h2>
  <p class="small muted">{t("storage.migrationHint")}</p>
  {#if current}
    <div class="formats">
      <div>{t("storage.current")}<strong>{current === "file" ? "JSON" : "SQLite"}</strong></div>
      <Icon name="arrow" size={20} />
      <div>{t("storage.target")}<strong>{target === "file" ? "JSON" : "SQLite"}</strong></div>
    </div>
    <button class="primary" disabled={!allowed("migrate")} onclick={() => ask("migrate")}>{t("storage.migrate")}</button>
  {/if}
</section>

<dialog bind:this={confirmDialog} aria-labelledby="action-title" aria-describedby="action-description">
  <h2 id="action-title">{actions[pending].label}</h2>
  <p id="action-description">{actions[pending].detail}</p>
  {#if pending !== "migrate"}<p><strong>{formatBytes(actions[pending].bytes)}</strong></p>{/if}
  <div class="stack">
    <button onclick={() => confirmDialog.close()}>{t("common.cancel")}</button>
    <button class:danger={pending !== "migrate"} class:primary={pending === "migrate"} disabled={!allowed(pending)} onclick={apply}>{actions[pending].label}</button>
  </div>
</dialog>

<style>
  .card, dialog { overflow-wrap: anywhere; font-variant-numeric: tabular-nums; }
  .usage h2 { color: var(--accent); margin: 0; }
  .total { display: flex; flex-wrap: wrap; gap: 0 .65rem; align-items: baseline; color: var(--muted); font-size: .85rem; }
  .total strong { color: var(--text); font-size: 2rem; letter-spacing: -.04em; font-weight: 700; }
  .stacked { margin: .55rem 0; display: flex; height: 18px; border-radius: 6px; overflow: hidden; background: var(--surface-2); }
  .locations, .leaf { display: flex; flex-wrap: wrap; justify-content: space-between; gap: .3rem; color: var(--muted); font-size: .8rem; }
  .locations { margin-bottom: .85rem; }
  bdi { color: var(--text); font-weight: 600; white-space: nowrap; }
  details { margin: 0; padding: 0; border: 0; }
  summary { display: grid; grid-template-columns: 1fr auto 10px; align-items: center; gap: .38rem .55rem; padding: .56rem 0; font-size: .92rem; font-weight: 550; color: var(--text); cursor: pointer; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  summary::after { content: ""; width: 6px; height: 6px; border-inline-end: 1.5px solid var(--muted); border-bottom: 1.5px solid var(--muted); transform: rotate(45deg); grid-column: 3; grid-row: 1; }
  details[open] summary::after { transform: rotate(225deg); }
  .category { display: flex; align-items: center; gap: .55rem; }
  .category::before { content: ""; flex: 0 0 .62rem; height: .62rem; background: var(--swatch); border-radius: 3px; }
  .track { grid-column: 1/-1; background: var(--surface-2); height: 5px; border-radius: 8px; overflow: hidden; }
  .track span { display: block; height: 100%; background: var(--swatch); border-radius: inherit; }
  .leaf { padding: .22rem 1.2rem; }
  .leaf:last-child { padding-bottom: .6rem; }
  .cleanup { display: grid; gap: .55rem; }
  .cleanup button { display: grid; grid-template-columns: auto 1fr auto; text-align: start; align-items: center; gap: .6rem; font-size: .88rem; padding: .8rem; color: var(--accent-strong); background: var(--accent-soft); border: 0; }
  .cleanup button.destructive { color: var(--danger); background: var(--danger-soft); }
  .cleanup bdi { font-size: .8rem; color: inherit; }
  .formats { background: var(--surface-2); color: var(--muted); font-size: .8rem; display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; padding: .75rem; border-radius: 10px; text-align: center; margin-bottom: .75rem; }
  .formats strong { display: block; font-size: 1rem; color: var(--text); }
  :global([dir="rtl"]) .formats :global(svg) { transform: scaleX(-1); }
  .migration button { width: 100%; }
  dialog { width: min(390px, calc(100vw - 2rem)); padding: 1.4rem; border: 1px solid var(--border); border-radius: 18px; background: var(--surface); color: var(--text); }
  dialog::backdrop { background: rgb(5 18 23 / 55%); }
  button.danger { background: var(--danger); color: var(--surface); }
</style>
