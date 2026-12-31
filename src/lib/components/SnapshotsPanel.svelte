<script lang="ts">
  import { errorText } from "../api";
  import { app, formatDate } from "../state.svelte";
  import { i18n, t } from "../i18n/index.svelte";
  import { storageApi, type SnapshotInfo, type SnapshotSettings, type SnapshotStatus } from "../storage";

  let { onchanged, onbusy }: { onchanged: () => Promise<void>; onbusy: (busy: boolean) => void } = $props();
  let settings = $state<SnapshotSettings | null>(null);
  let items = $state<SnapshotInfo[]>([]);
  let listLoaded = $state(false);
  let status = $state<SnapshotStatus | null>(null);
  let busy = $state(false);
  let message = $state("");
  let maxMiBInput = $state("");
  let maxMiBDirty = $state(false);
  let pending = $state<{ kind: "delete" | "restore"; item: SnapshotInfo } | null>(null);
  let confirmDialog: HTMLDialogElement;
  const stopped = $derived(app.server.state === "stopped" || app.server.state === "failed");
  const maxMiB = 512;

  $effect(() => { void load(app.server.state); });

  async function load(serverState = app.server.state) {
    listLoaded = false;
    try {
      const [nextSettings, nextStatus] = await Promise.all([storageApi.snapshotSettings(), storageApi.snapshotStatus()]);
      settings = nextSettings;
      status = nextStatus;
      if (!maxMiBDirty) maxMiBInput = String(Number((nextSettings.maxBytes / 1048576).toFixed(6)));
      if (stopped && serverState === app.server.state) {
        const result = await storageApi.snapshotList();
        if (stopped && serverState === app.server.state) { items = result; listLoaded = true; }
      } else items = [];
      return true;
    } catch (error) { message = errorText(error); return false; }
  }

  async function setEnabled(enabled: boolean) {
    if (!settings || busy || settings.enabled === enabled) return;
    const previous = settings;
    busy = true;
    message = "";
    settings = { ...previous, enabled };
    try { settings = await storageApi.setSnapshotSettings({ ...previous, enabled }); message = t("common.saved"); }
    catch (error) { settings = previous; message = errorText(error); }
    finally { busy = false; }
  }

  async function saveLimits() {
    if (!settings || busy) return;
    const count = settings.retention;
    const mib = Number(maxMiBInput);
    if (!Number.isInteger(count) || count < 1 || count > 100 || !Number.isFinite(mib) || mib <= 0 || mib > maxMiB) return;
    const maxBytes = maxMiBDirty ? Math.round(mib * 1048576) : settings.maxBytes;
    if (maxBytes < 1 || maxBytes > 536870912) return;
    busy = true;
    message = "";
    try {
      settings = await storageApi.setSnapshotSettings({ enabled: settings.enabled, retention: count, maxBytes });
      maxMiBDirty = false;
      maxMiBInput = String(Number((settings.maxBytes / 1048576).toFixed(6)));
      message = t("common.saved");
    } catch (error) { message = errorText(error); }
    finally { busy = false; }
  }

  async function create() {
    if (busy || !stopped) return;
    busy = true;
    onbusy(true);
    message = "";
    try { await storageApi.snapshotCreate(); if (await load()) message = t("snapshots.done"); }
    catch (error) { message = errorText(error); }
    finally { busy = false; onbusy(false); }
  }

  function ask(kind: "delete" | "restore", item: SnapshotInfo) {
    if (busy || !stopped) return;
    pending = { kind, item };
    confirmDialog.showModal();
  }

  async function confirmAction() {
    if (!pending || busy || !stopped) return;
    const request = pending;
    busy = true;
    onbusy(true);
    message = "";
    try {
      // Refresh immediately before a destructive action; never act on a stale row.
      const fresh = await storageApi.snapshotList();
      items = fresh;
      listLoaded = true;
      if (!fresh.some((item) => item.id === request.item.id)) {
        pending = null;
        confirmDialog.close();
        message = t("snapshots.restoreUnavailable");
        return;
      }
      if (request.kind === "delete") await storageApi.snapshotDelete(request.item.id);
      else { await storageApi.snapshotRestore(request.item.id); await onchanged(); }
      pending = null;
      confirmDialog.close();
      if (await load()) message = t("snapshots.done");
    } catch (error) { message = errorText(error); }
    finally { busy = false; onbusy(false); }
  }
</script>

<section class="card" aria-labelledby="snapshots-heading">
  <h2 id="snapshots-heading">{t("snapshots.title")}</h2>
  <p class="small">{t("snapshots.privacy")}</p>
  {#if settings}
    <label class="toggle">
      <span>{t("snapshots.automatic")}</span>
      <input type="checkbox" checked={settings.enabled} disabled={busy} onchange={(event) => void setEnabled(event.currentTarget.checked)} />
    </label>
    <p class="small muted">{t("snapshots.automaticHint")}</p>
    <label class="field">{t("snapshots.retention")}<input type="number" min="1" max="100" step="1" bind:value={settings.retention} disabled={busy} /></label>
    <label class="field">{t("snapshots.maxMiB")}<input type="number" min="0.000001" max="512" step="0.01" bind:value={maxMiBInput} oninput={() => (maxMiBDirty = true)} disabled={busy} /></label>
    <p class="small muted">{t("snapshots.retentionHint")}</p>
    <button onclick={saveLimits} disabled={busy || !Number.isInteger(settings.retention) || settings.retention < 1 || settings.retention > 100 || !Number.isFinite(Number(maxMiBInput)) || Number(maxMiBInput) <= 0 || Number(maxMiBInput) > maxMiB}>{t("common.save")}</button>
  {/if}
  {#if status?.lastError}<p class="notice error">{t("snapshots.lastError")}: {status.lastError}</p>{/if}
  {#if status?.lastCompleted}<p class="small">{t("snapshots.lastAutomatic")}: {formatDate(status.lastCompleted.created)}</p>{/if}
  <h3>{t("snapshots.saved")}</h3>
  {#if !stopped}<p>{t("common.stopServerFirst")}</p>{:else}
    <button onclick={create} disabled={busy}>{t("snapshots.create")}</button>
    {#if listLoaded && items.length === 0}<p>{t("snapshots.empty")}</p>{/if}
    {#each items as item (item.id)}
      <article class="snapshot">
        <p><strong>{formatDate(item.created)}</strong> · {new Intl.NumberFormat(i18n.formatTag, { maximumFractionDigits: 2 }).format(item.sizeBytes / 1048576)} MiB · {t(`snapshots.reason.${item.reason}`)}</p>
        <p class="small">{item.contents.keystore ? t("backup.signingKey") : t("backup.noSigningKey")} · {item.contents.serverKey ? t("backup.serverKey") : t("backup.noServerKey")} · {t("backup.accounts", { count: item.contents.accounts })}</p>
        <div class="row"><button onclick={() => ask("restore", item)} disabled={busy}>{t("backup.restore")}</button><button onclick={() => ask("delete", item)} disabled={busy}>{t("snapshots.delete")}</button></div>
      </article>
    {/each}
  {/if}
  {#if message}<p role="status">{message}</p>{/if}
</section>

<dialog bind:this={confirmDialog} aria-labelledby="snapshot-confirm-title" aria-describedby="snapshot-confirm-copy">
  {#if pending}
    <h2 id="snapshot-confirm-title">{pending.kind === "delete" ? t("snapshots.delete") : t("backup.restore")}</h2>
    <p id="snapshot-confirm-copy">{pending.kind === "delete" ? t("snapshots.deleteConfirm") : t("snapshots.restoreConfirm")}</p>
    <p class="small"><strong>{formatDate(pending.item.created)}</strong> · {new Intl.NumberFormat(i18n.formatTag, { maximumFractionDigits: 2 }).format(pending.item.sizeBytes / 1048576)} MiB</p>
    <div class="row"><button onclick={() => confirmDialog.close()} disabled={busy}>{t("common.cancel")}</button><button class="primary" onclick={confirmAction} disabled={busy}>{pending.kind === "delete" ? t("snapshots.delete") : t("backup.restore")}</button></div>
  {/if}
</dialog>

<style>
  .snapshot { border-top: 1px solid var(--border); margin-top: 1rem; padding-top: .5rem; overflow-wrap: anywhere; }
  dialog { color: var(--text); background: var(--surface); border: 1px solid var(--border); border-radius: .75rem; max-width: min(32rem, calc(100vw - 2rem)); }
  dialog::backdrop { background: rgb(0 0 0 / .55); }
</style>
