<script lang="ts">
  import { tick } from "svelte";
  // Offers the newer hd-mobile found by the last check; nothing without one.
  import { api, errorText, failureText } from "../api";
  import { app, formatBytes } from "../state.svelte";
  import { t } from "../i18n/index.svelte";
  import Rich from "./Rich.svelte";
  import ProgressView from "./ProgressView.svelte";
  import { shouldShowUpdate } from "../update-preferences";

  let { force = false, modal = false }: { force?: boolean; modal?: boolean } = $props();
  let dialog = $state<HTMLDialogElement | undefined>(undefined);
  let error = $state<string | null>(null);
  const visible = $derived(
    app.update && shouldShowUpdate(app.update.version, app.skippedUpdateVersion, app.updateDismissed, force),
  );

  const running = $derived(app.server.state !== "stopped" && app.server.state !== "failed");
  const outcome = $derived(app.updateOutcome);
  const installable = $derived(app.info?.isAndroid ? app.update?.apk : null);

  $effect(() => {
    if (modal && visible && !dialog?.open) {
      void tick().then(() => {
        const currentDialog = dialog;
        if (visible && currentDialog && !currentDialog.open) {
          currentDialog.showModal();
          currentDialog.querySelector<HTMLElement>("button")?.focus();
        }
      });
    } else if (dialog?.open) {
      dialog.close();
    }
  });

  function remindLater(event: Event) {
    event.preventDefault();
    if (!app.updating) app.dismissUpdate();
  }

  async function attempt(action: () => Promise<void>) {
    error = null;
    try {
      await action();
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

{#snippet updateCard(update: NonNullable<typeof app.update>)}
  <h2 id={modal ? "update-title" : undefined}><Rich key="update.available" params={{ version: update.version, current: app.info?.versions.app ?? "" }} /></h2>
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
  {#if app.updateDownloading}
    <p class="small" role="status">{t("update.downloadingBackground")}</p>
  {:else if app.updateReady}
    <p class="small" role="status">{t("update.ready")}</p>
  {/if}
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
      <button class="primary" onclick={() => app.installUpdate()} disabled={app.updating || app.updateDownloading || running}>
        {app.updating ? t("update.updating") : app.updateReady ? t("update.installReady") : t("update.install", { size: formatBytes(installable.downloadSize) })}
      </button>
    {/if}
    {#if app.updateDownloading}
      <button onclick={() => attempt(api.cancelUpdateDownload)}>{t("common.cancel")}</button>
    {:else if app.updating}
      <button onclick={() => attempt(api.cancelInstall)}>{t("common.cancel")}</button>
    {:else}
      <button onclick={() => attempt(() => api.openUrl(update.url))}>{t("update.github")}</button>
    {/if}
  </div>
  {#if modal && !app.updating}
    <div class="row dismiss-actions">
      <button onclick={() => app.dismissUpdate()}>{t("update.remindLater")}</button>
      <button class="link" onclick={() => app.dismissUpdate(true)}>{t("update.skipVersion")}</button>
    </div>
  {/if}
{/snippet}

{#if visible}
  {#if modal}
    <dialog bind:this={dialog} class="notice info update-modal" aria-labelledby="update-title" oncancel={remindLater}>
      {@render updateCard(app.update!)}
    </dialog>
  {:else}
    <section class="notice info update-card">
      {@render updateCard(app.update!)}
    </section>
  {/if}
{/if}

<style>
  .update-modal::backdrop {
    background: rgb(0 0 0 / 62%);
  }
  .update-modal {
    width: min(520px, 100%);
    max-height: 100%;
    overflow-y: auto;
    margin: 0;
    padding: 1.25rem;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    box-shadow: 0 16px 48px rgb(0 0 0 / 32%);
  }
  .dismiss-actions {
    margin-top: 0.75rem;
    justify-content: space-between;
  }
</style>
