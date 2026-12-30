<script lang="ts">
  // Offers the newer hd-mobile found by the last check; nothing without one.
  import { api, errorText, failureText } from "../api";
  import { app, formatBytes } from "../state.svelte";
  import { t } from "../i18n/index.svelte";
  import Rich from "./Rich.svelte";
  import ProgressView from "./ProgressView.svelte";

  let error = $state<string | null>(null);

  const running = $derived(app.server.state !== "stopped" && app.server.state !== "failed");
  const outcome = $derived(app.updateOutcome);
  const installable = $derived(app.info?.isAndroid ? app.update?.apk : null);

  async function attempt(action: () => Promise<void>) {
    error = null;
    try {
      await action();
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

{#if app.update}
  {const update = $derived(app.update)}
  <div class="notice info">
    <p><Rich key="update.available" params={{ version: update.version, current: app.info?.versions.app ?? "" }} /></p>
    {#if installable}
      <p class="small">
        {#if running}
          {t("update.stopServer")}
        {:else}
          {t("update.explain")}
        {/if}
      </p>
    {/if}
    <ProgressView task="update" />
    {#if outcome?.kind === "needsPermission"}
      <div class="notice warn small">
        {t("update.needsPermission")}
        <div>
          <button class="link" onclick={() => attempt(api.openInstallPermission)}>{t("common.openPermission")}</button>
        </div>
      </div>
    {:else if outcome?.kind === "cancelled"}
      <p class="small">{t("update.cancelled")}</p>
    {:else if outcome?.kind === "failed"}
      <div class="notice error small">{failureText(outcome.error)}</div>
    {/if}
    {#if error}
      <div class="notice error small">{error}</div>
    {/if}
    <div class="row">
      {#if installable}
        <button class="primary" onclick={() => app.installUpdate()} disabled={app.updating || running}>
          {app.updating ? t("update.updating") : t("update.install", { size: formatBytes(installable.downloadSize) })}
        </button>
      {/if}
      {#if app.updating}
        <button onclick={() => attempt(api.cancelInstall)}>{t("common.cancel")}</button>
      {:else}
        <button onclick={() => attempt(() => api.openUrl(update.url))}>{t("update.github")}</button>
      {/if}
    </div>
  </div>
{/if}
