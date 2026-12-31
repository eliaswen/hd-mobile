<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorText } from "../api";
  import { app } from "../state.svelte";
  import { t } from "../i18n/index.svelte";
  let { checkingEnabled }: { checkingEnabled: boolean } = $props();
  let enabled = $state(false);
  let saving = $state(true);
  let error = $state<string | null>(null);

  onMount(async () => {
    try { enabled = await api.getAutoDownload(); }
    catch (e) { error = errorText(e); }
    finally { saving = false; }
  });

  async function change(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const next = input.checked;
    saving = true;
    error = null;
    try { await api.setAutoDownload(next); enabled = next; }
    catch (e) { error = errorText(e); input.checked = enabled; }
    finally { saving = false; }
  }
</script>

{#if app.info?.isAndroid}
<label class="toggle">
  <span>{t("update.autoDownload")}<br />
    <span class="small muted">{t(checkingEnabled ? "update.autoDownloadHelp" : "update.autoDownloadPaused")}</span>
  </span>
  <input type="checkbox" checked={enabled} disabled={saving} onchange={change} />
</label>
{#if error}<p class="notice error small">{error}</p>{/if}
{/if}
