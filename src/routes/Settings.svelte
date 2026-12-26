<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorText, type BackupContents, type LogLevel, type ServerSettings, type Step, type Storage } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import { editor } from "../lib/assets.svelte";
  import { i18n, languages, t, type Locale } from "../lib/i18n/index.svelte";
  import Rich from "../lib/components/Rich.svelte";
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
        text: app.server.state === "running" ? t("settings.savedRestart") : t("common.saved"),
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
      if (!app.update) updateMessage = { text: t("settings.upToDate"), tone: "ok" };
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
      c.keystore ? t("backup.signingKey") : t("backup.noSigningKey"),
      c.serverKey ? t("backup.serverKey") : t("backup.noServerKey"),
      t("backup.accounts", { count: c.accounts }),
      t("backup.settings"),
    ];
    return parts.join(", ");
  }

  async function exportBackup() {
    backupMessage = null;
    if (encrypt && passphrase.length < 8) {
      backupMessage = { text: t("backup.tooShort"), tone: "error" };
      return;
    }
    if (encrypt && passphrase !== passphrase2) {
      backupMessage = { text: t("backup.mismatch"), tone: "error" };
      return;
    }
    backupBusy = true;
    try {
      const contents = await api.backupExport(encrypt ? passphrase : null);
      if (contents) {
        backupMessage = { text: t("backup.exported", { contents: describe(contents) }), tone: "ok" };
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
      backupMessage = { text: t("backup.restored", { contents: describe(contents) }), tone: "ok" };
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

<h1>{t("common.settings")}</h1>

<section class="card">
  <h2>{t("settings.language")}</h2>
  <select
    aria-label={t("settings.language")}
    bind:value={() => i18n.choice ?? "", (choice) => void i18n.choose((choice || null) as Locale | null)}
  >
    <option value="">{t("settings.languageSystem")}</option>
    {#each Object.entries(languages) as [tag, language] (tag)}
      <option value={tag} lang={tag}>{language.name}</option>
    {/each}
  </select>
</section>

<section class="card">
  <h2>{t("settings.server")}</h2>
  {#if form}
    <label class="toggle">
      <span>{t("settings.launchGame")}<br /><span class="small muted">{t("settings.launchGameHint")}</span></span>
      <input type="checkbox" bind:checked={form.launchGame} />
    </label>
    <label class="toggle">
      <span>{t("settings.idleStop")}<br /><span class="small muted">{t("settings.idleStopHint")}</span></span>
      <input type="checkbox" bind:checked={idleOn} />
    </label>
    {#if idleOn}
      <label class="field">
        {t("settings.idleMinutes")}
        <input type="number" min="1" max="1440" bind:value={idleMinutes} />
      </label>
    {/if}
    <label class="field">
      {t("settings.logLevel")}
      <select bind:value={form.logLevel}>
        {#each levels as level (level)}
          <option value={level}>{level}</option>
        {/each}
      </select>
    </label>
    <label class="field">
      {t("settings.storage")}
      <select bind:value={form.storage}>
        <option value="file">{t("settings.storageFiles")}</option>
        <option value="sqlite">{t("settings.storageSqlite")}</option>
      </select>
    </label>
    <p class="small muted">{t("settings.storageHint")}</p>
    {#if form.storage !== savedStorage}
      <div class="notice warn small">
        <Rich key="settings.storageWarning" />
      </div>
    {/if}
    <label class="field">
      {t("settings.cash")}
      <input type="number" min="0" placeholder={t("settings.serverDefault")} bind:value={form.cash} />
    </label>
    <label class="field">
      {t("settings.diamonds")}
      <input type="number" min="0" placeholder={t("settings.serverDefault")} bind:value={form.diamonds} />
    </label>
    <label class="toggle">
      <span>
        {t("settings.kick")}<br /><span class="small muted">
          {t("settings.kickHint")}
        </span>
      </span>
      <input type="checkbox" bind:checked={form.kickOnDesync} />
    </label>
    {#if !form.kickOnDesync}
      <div class="notice warn small">
        <Rich key="settings.kickWarning" />
      </div>
    {/if}
    <label class="toggle">
      <span>{t("settings.captures")}<br /><span class="small muted">{t("settings.capturesHint")}</span></span>
      <input type="checkbox" bind:checked={form.captures} />
    </label>
    <details>
      <summary>{t("settings.advanced")}</summary>
      <label class="toggle">
        <span>{t("settings.devFriends")}<br /><span class="small muted">{t("settings.devFriendsHint")}</span></span>
        <input type="checkbox" bind:checked={form.devFriends} />
      </label>
    </details>
    <button class="primary" onclick={save}>{t("common.save")}</button>
  {/if}
  {#if saved}
    <div class="notice {saved.tone}">{saved.text}</div>
  {/if}
</section>

<section class="card">
  <h2>{t("files.title")}</h2>
  {#if app.setup?.files.clientAssets}
    <p class="small">{t("settings.filesText")}</p>
    {#if editor.dirty}
      <p class="small"><Rich key="settings.filesUnsaved" params={{ name: editor.name ?? "" }} /></p>
    {/if}
    <button onclick={onassets}>{t("settings.filesEdit")}</button>
  {:else}
    <p class="small">
      {t("settings.filesMissing")}
    </p>
    <button onclick={() => redo("resources")}>{t("setup.resources.button")}</button>
  {/if}
</section>

<section class="card">
  <h2>{t("settings.updates")}</h2>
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
        {t("settings.updateCheck")}<br /><span class="small muted">{t("settings.updateCheckHint")}</span>
      </span>
      <input
        type="checkbox"
        bind:checked={() => updateCheck ?? true, (enabled) => void toggleUpdateCheck(enabled)}
      />
    </label>
  {/if}
  <button onclick={checkNow} disabled={checking || app.updating}>{checking ? t("common.checking") : t("settings.checkNow")}</button>
  {#if updateMessage}
    <div class="notice {updateMessage.tone}">{updateMessage.text}</div>
  {/if}
  {#if outdated.resources}
    <div class="notice warn">
      {t("settings.oldResources", {
        old: app.setup?.records.resources?.dumperVersion ?? "",
        new: app.info?.versions.dumper ?? "",
      })}
      <div><button class="link" onclick={() => redo("resources")}>{t("settings.oldResourcesRedo")}</button></div>
    </div>
  {/if}
  {#if outdated.patch}
    <div class="notice warn">
      {t("settings.oldPatch", {
        old: app.setup?.records.patch?.patcherVersion ?? "",
        new: app.info?.versions.patcher ?? "",
      })}
      {#if app.setup?.records.patch?.package === "com.supercell.hayday"}
        {t("settings.oldPatchSeparate")}
      {:else}
        {t("settings.oldPatchUpdate")}
      {/if}
      <div><button class="link" onclick={() => redo("patch")}>{t("settings.oldPatchRedo")}</button></div>
    </div>
  {/if}
</section>

<section class="card">
  <h2>{t("backup.title")}</h2>
  <div class="notice warn small">
    {t("backup.warning")}
  </div>
  <p class="small">{t("backup.contents")}</p>

  <label class="toggle">
    <span>{t("backup.encrypt")}</span>
    <input type="checkbox" bind:checked={encrypt} />
  </label>
  {#if encrypt}
    <label class="field">
      {t("backup.passphrase")}
      <input type="password" autocomplete="new-password" bind:value={passphrase} />
    </label>
    <label class="field">
      {t("backup.repeat")}
      <input type="password" autocomplete="new-password" bind:value={passphrase2} />
    </label>
    <p class="small muted">{t("backup.noRecovery")}</p>
  {:else}
    <div class="notice error small">
      {t("backup.plainWarning")}
    </div>
  {/if}
  {#if app.server.state === "running"}
    <p class="small">{t("backup.stopToExport")}</p>
  {/if}
  <div class="row">
    <button class="primary" onclick={exportBackup} disabled={backupBusy || app.server.state === "running"}>{t("backup.export")}</button>
    <button onclick={pickBackup} disabled={backupBusy || importEncrypted !== null}>{t("backup.import")}</button>
  </div>

  {#if importEncrypted !== null}
    <div class="notice info">
      <p>
        {t("backup.replaces")}
        {#if app.server.state === "running"}<strong>{t("common.stopServerFirst")}</strong>{/if}
      </p>
      {#if importEncrypted}
        <label class="field">
          {t("backup.importPassphrase")}
          <input type="password" autocomplete="current-password" bind:value={importPassphrase} />
        </label>
      {/if}
      <div class="row">
        <button class="primary" onclick={importBackup} disabled={backupBusy || app.server.state === "running"}>
          {t("backup.restore")}
        </button>
        <button onclick={cancelImport} disabled={backupBusy}>{t("common.cancel")}</button>
      </div>
    </div>
  {/if}
  {#if backupMessage}
    <div class="notice {backupMessage.tone}">{backupMessage.text}</div>
  {/if}
</section>

<section class="card about">
  <h2>{t("about.title")}</h2>
  <p class="small">{t("about.text")}</p>
  <p class="small"><Rich key="about.legal" /></p>
  <details>
    <summary>{t("about.licences")}</summary>
    <p class="small">{t("about.licencesText")}</p>
  </details>
  <details>
    <summary>{t("about.ai")}</summary>
    <p class="small">{t("about.aiText")}</p>
  </details>
</section>

<style>
  .update-check {
    margin-top: 0.9rem;
  }
</style>
