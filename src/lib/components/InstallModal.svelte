<script lang="ts">
  // Shown when Install is tapped: what Android will ask next, before the
  // installer opens. Continue starts the install.
  import type { Skin } from "../skin";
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

  const installText = $derived(
    skin === "xiaomi"
      ? "Tap Install at the bottom. If Xiaomi's installer scans the app and warns about it, choose to continue the installation."
      : "Tap Install. It says update instead of install if a patched build is already there.",
  );
</script>

<dialog bind:this={dialog} oncancel={(e) => (e.preventDefault(), oncancel())} aria-labelledby="install-modal-title">
  <div class="sheet">
    <h2 id="install-modal-title">Before you install</h2>
    <p class="small muted">Android will show these screens next.</p>

    <section>
      <h3><span class="n">1</span> Confirm the install</h3>
      <p class="small">{installText}</p>
      <InstallerScreen {skin} />
    </section>

    <section>
      <h3><span class="n">2</span> Get past Google Play Protect</h3>
      <p class="small">
        Play Protect may block the game because it was made for an older Android. Tap <strong>More details</strong>…
      </p>
      <PlayProtectScreen {skin} expanded={false} />
      <p class="small then">…then <strong>Install anyway</strong>. Do not tap OK: that cancels the install.</p>
      <PlayProtectScreen {skin} expanded={true} />
    </section>

    <div class="actions">
      <button onclick={oncancel}>Cancel</button>
      <button class="primary" onclick={oncontinue}>Continue</button>
    </div>
  </div>
</dialog>

<style>
  dialog {
    border: none;
    padding: 0;
    width: min(560px, calc(100vw - 2rem));
    max-height: calc(100vh - 3rem);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 12px 40px rgb(0 0 0 / 30%);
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
  .then {
    margin-top: 0.8rem;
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
