<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorText, type BackupContents, type LogLevel, type ServerSettings, type Step, type Storage } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import { editor } from "../lib/assets.svelte";
  import UpdatePrompt from "../lib/components/UpdatePrompt.svelte";

  let { onsetup, onassets }: { onsetup: () => void; onassets: () => void } = $props();

  let form = $state<ServerSettings | null>(null);
  let savedStorage = $state<Storage>("file");
  let idleOn = $state(false);
  let idleMinutes = $state(30);
  let saved = $state<{ text: string; tone: string } | null>(null);

  onMount(async () => {
    try {
      load(await api.getSettings());
      updateCheck = await api.getUpdateCheck();
    } catch (e) {
      saved = { text: errorText(e), tone: "error" };
    }
  });

  function load(s: ServerSettings) {
    form = s;
    savedStorage = s.storage;
    idleOn = s.idleStopMinutes !== null;
    idleMinutes = s.idleStopMinutes ?? 30;
  }

  function numberOrNull(v: unknown): number | null {
    if (v === null || v === undefined || v === "") return null;
    const n = Number(v);
    return Number.isFinite(n) ? Math.max(0, Math.floor(n)) : null;
  }

  async function save() {
    if (!form) return;
    saved = null;
    const next: ServerSettings = {
      ...form,
      idleStopMinutes: idleOn ? numberOrNull(idleMinutes) : null,
      cash: numberOrNull(form.cash),
      diamonds: numberOrNull(form.diamonds),
    };
    try {
      load(await api.updateSettings(next));
      saved = {
        text: app.server.state === "running" ? "Saved. Restart the server to apply server options." : "Saved.",
        tone: "ok",
      };
    } catch (e) {
      saved = { text: errorText(e), tone: "error" };
    }
  }

  const levels: LogLevel[] = ["error", "warn", "info", "debug", "trace"];

  // Updates
  let updateCheck = $state<boolean | null>(null);
  let checking = $state(false);
  let updateMessage = $state<{ text: string; tone: string } | null>(null);

  async function toggleUpdateCheck(enabled: boolean) {
    updateMessage = null;
    updateCheck = enabled;
    try {
      await api.setUpdateCheck(enabled);
    } catch (e) {
      updateCheck = !enabled;
      updateMessage = { text: errorText(e), tone: "error" };
    }
  }

  async function checkNow() {
    updateMessage = null;
    checking = true;
    try {
      await app.checkUpdate(false);
      if (!app.update) updateMessage = { text: "hd-mobile is up to date.", tone: "ok" };
    } catch (e) {
      updateMessage = { text: errorText(e), tone: "error" };
    } finally {
      checking = false;
    }
  }

  const outdated = $derived(app.setup?.outdated ?? { resources: false, patch: false });
  async function redo(step: Step) {
    try {
      app.setup = await api.redoStep(step);
      onsetup();
    } catch (e) {
      saved = { text: errorText(e), tone: "error" };
    }
  }

  // Backup
  let encrypt = $state(true);
  let passphrase = $state("");
  let passphrase2 = $state("");
  let backupMessage = $state<{ text: string; tone: string } | null>(null);
  let importEncrypted = $state<boolean | null>(null);
  let importPassphrase = $state("");
  let backupBusy = $state(false);

  function describe(c: BackupContents): string {
    const parts = [
      c.keystore ? "signing key" : "no signing key yet",
      c.serverKey ? "server key" : "no server key yet",
      `${c.accounts} account file${c.accounts === 1 ? "" : "s"}`,
      "settings",
    ];
    return parts.join(", ");
  }

  async function exportBackup() {
    backupMessage = null;
    if (encrypt && passphrase.length < 8) {
      backupMessage = { text: "Use a passphrase of at least 8 characters.", tone: "error" };
      return;
    }
    if (encrypt && passphrase !== passphrase2) {
      backupMessage = { text: "The passphrases do not match.", tone: "error" };
      return;
    }
    backupBusy = true;
    try {
      const contents = await api.backupExport(encrypt ? passphrase : null);
      if (contents) {
        backupMessage = { text: `Backup saved: ${describe(contents)}.`, tone: "ok" };
        passphrase = passphrase2 = "";
      }
    } catch (e) {
      backupMessage = { text: errorText(e), tone: "error" };
    } finally {
      backupBusy = false;
    }
  }

  async function pickBackup() {
    backupMessage = null;
    importEncrypted = null;
    backupBusy = true;
    try {
      const picked = await api.backupPick();
      if (picked.kind === "picked") importEncrypted = picked.encrypted;
    } catch (e) {
      backupMessage = { text: errorText(e), tone: "error" };
    } finally {
      backupBusy = false;
    }
  }

  async function importBackup() {
    backupMessage = null;
    backupBusy = true;
    try {
      const contents = await api.backupImport(importEncrypted ? importPassphrase : null);
      backupMessage = { text: `Restored: ${describe(contents)}.`, tone: "ok" };
      importEncrypted = null;
      importPassphrase = "";
      load(await api.getSettings());
      updateCheck = await api.getUpdateCheck();
      await app.refresh();
    } catch (e) {
      backupMessage = { text: errorText(e), tone: "error" };
    } finally {
      backupBusy = false;
    }
  }

  async function cancelImport() {
    importEncrypted = null;
    importPassphrase = "";
    await api.backupDiscard();
  }
</script>

<h1>Settings</h1>

<section class="card">
  <h2>Server</h2>
  {#if form}
    <label class="toggle">
      <span>Open Hay Day on Play<br /><span class="small muted">Starts the game once the server is up</span></span>
      <input type="checkbox" bind:checked={form.launchGame} />
    </label>
    <label class="toggle">
      <span>Stop when idle<br /><span class="small muted">After a while with no game connection</span></span>
      <input type="checkbox" bind:checked={idleOn} />
    </label>
    {#if idleOn}
      <label class="field">
        Minutes without a connection
        <input type="number" min="1" max="1440" bind:value={idleMinutes} />
      </label>
    {/if}
    <label class="field">
      Log level
      <select bind:value={form.logLevel}>
        {#each levels as level (level)}
          <option value={level}>{level}</option>
        {/each}
      </select>
    </label>
    <label class="field">
      Farm storage
      <select bind:value={form.storage}>
        <option value="file">Files (JSON)</option>
        <option value="sqlite">SQLite database</option>
      </select>
    </label>
    <p class="small muted">SQLite performs better on cheaper phones with slow storage.</p>
    {#if form.storage !== savedStorage}
      <div class="notice warn small">
        <strong>Your farms are not moved.</strong> There is no migration between files and SQLite: the first time you
        switch, the game starts with a new farm. Your current farm stays on this phone and returns if you switch back.
      </div>
    {/if}
    <label class="field">
      Starting cash for new accounts
      <input type="number" min="0" placeholder="Server default" bind:value={form.cash} />
    </label>
    <label class="field">
      Starting diamonds for new accounts
      <input type="number" min="0" placeholder="Server default" bind:value={form.diamonds} />
    </label>
    <label class="toggle">
      <span>
        Kick on desync<br /><span class="small muted">
          Disconnects the game when its farm no longer matches the server's, so you don't lose more progress
        </span>
      </span>
      <input type="checkbox" bind:checked={form.kickOnDesync} />
    </label>
    {#if !form.kickOnDesync}
      <div class="notice warn small">
        <strong>Your gameplay might not be synced on the server.</strong> After a desync the game keeps running, but
        what you do may not be saved and can be gone the next time you connect.
      </div>
    {/if}
    <label class="toggle">
      <span>Connection captures<br /><span class="small muted">Records every session; grows without limit</span></span>
      <input type="checkbox" bind:checked={form.captures} />
    </label>
    <details>
      <summary>Advanced</summary>
      <label class="toggle">
        <span>Development friends<br /><span class="small muted">Adds reset and resource helpers as friends</span></span>
        <input type="checkbox" bind:checked={form.devFriends} />
      </label>
    </details>
    <button class="primary" onclick={save}>Save</button>
  {/if}
  {#if saved}
    <div class="notice {saved.tone}">{saved.text}</div>
  {/if}
</section>

<section class="card">
  <h2>Game files</h2>
  {#if app.setup?.files.clientAssets}
    <p class="small">Edit the game's tables and texts. The server sends the changed files to the game.</p>
    {#if editor.dirty}
      <p class="small"><strong>{editor.name}</strong> has unsaved changes.</p>
    {/if}
    <button onclick={onassets}>Edit game files</button>
  {:else}
    <p class="small">
      To edit the game's tables and texts, the server needs a copy of the game's files, made together with its
      resources. You need the Hay Day APK for this.
    </p>
    <button onclick={() => redo("resources")}>Generate resources</button>
  {/if}
</section>

<section class="card">
  <h2>Updates</h2>
  {#if app.info}
    <dl class="facts">
      <dt>hd-mobile</dt>
      <dd>{app.info.versions.app}</dd>
      <dt>hd-patcher</dt>
      <dd>{app.info.versions.patcher}</dd>
      <dt>hd-dumper</dt>
      <dd>{app.info.versions.dumper}</dd>
      <dt>hd-server</dt>
      <dd>{app.info.versions.server}</dd>
    </dl>
  {/if}
  <UpdatePrompt />
  {#if updateCheck !== null}
    <label class="toggle update-check">
      <span>
        Check for updates<br /><span class="small muted">Asks GitHub for a new version when the app starts</span>
      </span>
      <input
        type="checkbox"
        bind:checked={() => updateCheck ?? true, (enabled) => void toggleUpdateCheck(enabled)}
      />
    </label>
  {/if}
  <button onclick={checkNow} disabled={checking || app.updating}>{checking ? "Checking…" : "Check now"}</button>
  {#if updateMessage}
    <div class="notice {updateMessage.tone}">{updateMessage.text}</div>
  {/if}
  {#if outdated.resources}
    <div class="notice warn">
      The resources were made by hd-dumper {app.setup?.records.resources?.dumperVersion}; this build has
      {app.info?.versions.dumper}.
      <div><button class="link" onclick={() => redo("resources")}>Generate them again</button></div>
    </div>
  {/if}
  {#if outdated.patch}
    <div class="notice warn">
      The game was patched by hd-patcher {app.setup?.records.patch?.patcherVersion}; this build has
      {app.info?.versions.patcher}.
      {#if app.setup?.records.patch?.package === "com.supercell.hayday"}
        Re-patching installs the game as a separate app, “Hay Day 1.43.150”, which starts without your current game's
        local data. The current game stays installed.
      {:else}
        Re-patching installs as an update and keeps your game data.
      {/if}
      <div><button class="link" onclick={() => redo("patch")}>Patch again</button></div>
    </div>
  {/if}
</section>

<section class="card">
  <h2>Backup</h2>
  <div class="notice warn small">
    Without a backup, reinstalling this app creates a new signing key and a new server key: the game then has to be
    uninstalled (losing its local data) and patched again, and the server starts with no accounts.
  </div>
  <p class="small">The backup holds the signing key and its password, the server key, the accounts and the settings.</p>

  <label class="toggle">
    <span>Encrypt with a passphrase</span>
    <input type="checkbox" bind:checked={encrypt} />
  </label>
  {#if encrypt}
    <label class="field">
      Passphrase
      <input type="password" autocomplete="new-password" bind:value={passphrase} />
    </label>
    <label class="field">
      Repeat passphrase
      <input type="password" autocomplete="new-password" bind:value={passphrase2} />
    </label>
    <p class="small muted">There is no way to recover a forgotten passphrase.</p>
  {:else}
    <div class="notice error small">
      The file will hold your signing key, its password and the server key in plain form. Anyone with the file can
      sign apps as this install and read your accounts. Store it somewhere private.
    </div>
  {/if}
  {#if app.server.state === "running"}
    <p class="small">Stop the server to export a backup.</p>
  {/if}
  <div class="row">
    <button class="primary" onclick={exportBackup} disabled={backupBusy || app.server.state === "running"}>Export backup</button>
    <button onclick={pickBackup} disabled={backupBusy || importEncrypted !== null}>Import backup</button>
  </div>

  {#if importEncrypted !== null}
    <div class="notice info">
      <p>
        Importing replaces this install's signing key, server key, accounts and settings.
        {#if app.server.state === "running"}<strong>Stop the server first.</strong>{/if}
      </p>
      {#if importEncrypted}
        <label class="field">
          Backup passphrase
          <input type="password" autocomplete="current-password" bind:value={importPassphrase} />
        </label>
      {/if}
      <div class="row">
        <button class="primary" onclick={importBackup} disabled={backupBusy || app.server.state === "running"}>
          Restore
        </button>
        <button onclick={cancelImport} disabled={backupBusy}>Cancel</button>
      </div>
    </div>
  {/if}
  {#if backupMessage}
    <div class="notice {backupMessage.tone}">{backupMessage.text}</div>
  {/if}
</section>

<section class="card about">
  <h2>About</h2>
  <p class="small">
    hd-mobile patches a Hay Day APK you supply and runs a private server for it on this phone. It is for sideloading
    only and is not on any app store.
  </p>
  <p class="small">
    <strong>Not affiliated with Supercell.</strong> This project is not affiliated with, endorsed by or sponsored by
    Supercell. Using a modified client is not compatible with the Supercell Terms of Service; do not use it with your
    Supercell account or against Supercell's servers. "Hay Day" and "Supercell" are trademarks of their owners and are
    named only to describe compatibility. You are responsible for using it lawfully and only with an APK you are
    entitled to use. See LEGAL.md in the repository for the full notice.
  </p>
  <details>
    <summary>Licences</summary>
    <p class="small">
      hd-mobile, hd-patcher, hd-dumper and hd-server are released under the MIT License, © 2026 Elias Wendland. The app
      is built with Tauri, Svelte and many Rust and JavaScript libraries under their own (mostly MIT and Apache-2.0)
      licences.
    </p>
  </details>
  <details>
    <summary>AI usage</summary>
    <p class="small">
      This project was almost exclusively written by AI, including code, comments and documentation. I reviewed
      everything, but since some people are uncomfortable with AI-written code, I'm pointing it out. Claude Opus 5.5
      wrote the app; a human reviewed and tested it.
    </p>
  </details>
</section>

<style>
  .update-check {
    margin-top: 0.9rem;
  }
</style>
