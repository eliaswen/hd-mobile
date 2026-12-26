<script lang="ts">
  // Offers the newer hd-mobile found by the last check; nothing without one.
  import { api, errorText } from "../api";
  import { app, formatBytes } from "../state.svelte";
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
    <p><strong>hd-mobile {update.version} is available.</strong> You have {app.info?.versions.app}.</p>
    {#if installable}
      <p class="small">
        {#if running}
          Stop the server to install it here.
        {:else}
          Android asks you to confirm and closes the app to update it. Open it again afterwards.
        {/if}
      </p>
    {/if}
    <ProgressView task="update" />
    {#if outcome?.kind === "needsPermission"}
      <div class="notice warn small">
        Allow installs from hd-mobile first, then come back and try again.
        <div>
          <button class="link" onclick={() => attempt(api.openInstallPermission)}>Open the permission screen</button>
        </div>
      </div>
    {:else if outcome?.kind === "cancelled"}
      <p class="small">The update was cancelled.</p>
    {:else if outcome?.kind === "failed"}
      <div class="notice error small">{outcome.message}</div>
    {/if}
    {#if error}
      <div class="notice error small">{error}</div>
    {/if}
    <div class="row">
      {#if installable}
        <button class="primary" onclick={() => app.installUpdate()} disabled={app.updating || running}>
          {app.updating ? "Updating…" : `Download and install (${formatBytes(installable.size)})`}
        </button>
      {/if}
      {#if app.updating}
        <button onclick={() => attempt(api.cancelInstall)}>Cancel</button>
      {:else}
        <button onclick={() => attempt(() => api.openUrl(update.url))}>View on GitHub</button>
      {/if}
    </div>
  </div>
{/if}
