<script lang="ts">
  // Shown when Install is tapped: what Android will ask next, before the
  // installer opens. Continue starts the install.
  import { t } from "../i18n/index.svelte";
  import type { Skin } from "../skin";
  import Rich from "./Rich.svelte";
  import InstallerScreen from "./mock/InstallerScreen.svelte";
  import PlayProtectScreen from "./mock/PlayProtectScreen.svelte";

  let {
    open,
    skin,
    oncontinue,
    oncancel,
  }: { open: boolean; skin: Skin; oncontinue: () => void; oncancel: () => void } = $props();

  let dialog = $state<HTMLDialogElement | null>(null);

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    else if (!open && dialog.open) dialog.close();
  });
</script>

<dialog bind:this={dialog} oncancel={(e) => (e.preventDefault(), oncancel())} aria-labelledby="install-modal-title">
  <div class="sheet">
    <h2 id="install-modal-title">{t("installModal.title")}</h2>

    {#if open}
      <!-- Mounted only while open, so the animations start from the top. -->
      <section>
        <h3><span class="n">1</span> {t("installModal.confirm")}</h3>
        <p class="small"><Rich key={skin === "xiaomi" ? "installModal.xiaomi" : "installModal.text"} /></p>
        <InstallerScreen {skin} />
      </section>

      <section>
        <h3><span class="n">2</span> {t("installModal.playProtect")}</h3>
        <p class="small">
          <Rich key="installModal.playProtectText" />
        </p>
        <PlayProtectScreen {skin} />
      </section>
    {/if}

    <div class="actions">
      <button onclick={oncancel}>{t("common.cancel")}</button>
      <button class="primary" onclick={oncontinue}>{t("common.continue")}</button>
    </div>
  </div>
</dialog>

<style>
  dialog {
    border: none;
    padding: 0;
    width: min(560px, calc(100vw - 2rem));
    /* Centred between the status bar and the navigation bar, not under them. */
    inset: env(safe-area-inset-top) 0 env(safe-area-inset-bottom);
    max-height: calc(100vh - env(safe-area-inset-top) - env(safe-area-inset-bottom) - 2rem);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 12px 40px rgb(0 0 0 / 30%);
  }
  /* Not a second max-height above: with env() in it, a WebView without dvh
     (Android 6 stops at 106) would drop both. */
  @supports (height: 100dvh) {
    dialog {
      max-height: calc(100dvh - env(safe-area-inset-top) - env(safe-area-inset-bottom) - 2rem);
    }
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 55%);
  }
  .sheet {
    padding: 1.1rem 1rem 0;
  }
  section {
    background: var(--surface-2);
    border-radius: 12px;
    padding: 0.8rem;
    margin-bottom: 0.9rem;
  }
  h3 {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .n {
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-size: 0.75rem;
    background: var(--accent);
    color: var(--on-accent);
  }
  .actions {
    position: sticky;
    bottom: 0;
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    padding: 0.8rem 0 1rem;
    background: var(--surface);
  }
</style>
