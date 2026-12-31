<script lang="ts">
  import { errorText } from "../api";
  import { t } from "../i18n/index.svelte";
  import { storageApi, type SnapshotSettings } from "../storage";

  let settings = $state<SnapshotSettings | null>(null);
  let busy = $state(false);
  let message = $state("");

  $effect(() => { void load(); });

  async function load() {
    try { settings = await storageApi.snapshotSettings(); }
    catch (error) { message = errorText(error); }
  }

  async function setEnabled(enabled: boolean) {
    if (!settings || busy || settings.enabled === enabled) return;
    const previous = settings;
    busy = true;
    message = "";
    settings = { ...previous, enabled };
    try {
      settings = await storageApi.setSnapshotSettings({ ...previous, enabled });
      message = t("common.saved");
    } catch (error) {
      settings = previous;
      message = errorText(error);
    } finally { busy = false; }
  }
</script>

<div class="automatic-backup">
  {#if settings}
    <label class="toggle">
      <span>{t("snapshots.automatic")}</span>
      <input type="checkbox" checked={settings.enabled} disabled={busy} aria-describedby="automatic-backup-hint" onchange={(event) => void setEnabled(event.currentTarget.checked)} />
    </label>
    <p class="small muted" id="automatic-backup-hint">{t("snapshots.automaticHint")}</p>
  {:else if !message}
    <p class="small" role="status">{t("common.checking")}</p>
  {/if}
  {#if message}<p role="status">{message}</p>{/if}
</div>

<style>
  .automatic-backup { border-bottom: 1px solid var(--border); margin-bottom: 1rem; }
  .toggle { margin-bottom: .15rem; }
</style>
