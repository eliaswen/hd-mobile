<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorText, type BackupContents, type LogLevel, type ServerSettings } from "../lib/api";
  import FarmPanel from "../lib/components/FarmPanel.svelte";
  import StoragePanel from "../lib/components/StoragePanel.svelte";
  import SnapshotsPanel from "../lib/components/SnapshotsPanel.svelte";
  import { app } from "../lib/state.svelte";
  import AutomaticBackup from "../lib/components/AutomaticBackup.svelte";
  import AutoDownload from "../lib/components/AutoDownload.svelte";
  import { i18n, languages, t, type Locale } from "../lib/i18n/index.svelte";
  import Rich from "../lib/components/Rich.svelte";
  import UpdatePrompt from "../lib/components/UpdatePrompt.svelte";
  import Icon from "../lib/components/Icon.svelte";
  import ServerSummary from "../lib/components/ServerSummary.svelte";

  const tiles = [
    ["farm", "farm", "farm.title"],
    ["server", "settings", "settings.server"],
    ["backup", "backup", "backup.title"],
    ["snapshots", "snapshots", "snapshots.title"],
    ["storage", "storage", "storage.title"],
    ["updates", "download", "settings.updates"],
    ["files", "files", "files.title"],
    ["about", "info", "settings.other"],
  ] as const;
  type Panel = (typeof tiles)[number][0];
  let panel = $state<Panel | null>(null);
  let operationBusy = $state(false);
  let { unread, onview }: { unread: string[]; onview: (id: string) => void } = $props();
  const newLabel = $derived(t("settings.newIn", { version: app.info?.versions.app ?? "" }));

  function openPanel(id: Panel | null) {
    panel = id;
    if (id) onview(id);
    window.scrollTo(0, 0);
  }

  let form = $state<ServerSettings | null>(null);
  let idleOn = $state(false);
  let idleMinutes = $state(30);
  let settingsBusy = $state(false);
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
    idleOn = s.idleStopMinutes !== null;
    idleMinutes = s.idleStopMinutes ?? 30;
  }

  async function reloadAfterChange() {
    form = null;
    load(await api.getSettings());
    updateCheck = await api.getUpdateCheck();
    await app.refresh();
  }

  function numberOrNull(v: unknown): number | null {
    if (v === null || v === undefined || v === "") return null;
    const n = Number(v);
    return Number.isFinite(n) ? Math.max(0, Math.floor(n)) : null;
  }

  async function save() {
    if (!form || settingsBusy || telemetryBusy) return;
    settingsBusy = true;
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
    } finally {
      settingsBusy = false;
    }
  }

  const levels: LogLevel[] = ["error", "warn", "info", "debug", "trace"];

  // Telemetry is saved independently from the server form.
  let telemetryDialog = $state<HTMLDialogElement | null>(null);
  let telemetryBusy = $state(false);
  let telemetryMessage = $state<{ text: string; tone: string } | null>(null);

  function toggleTelemetry(enabled: boolean) {
    if (enabled) void saveTelemetry(true);
    else telemetryDialog?.showModal();
  }

  async function saveTelemetry(enabled: boolean) {
    telemetryDialog?.close();
    telemetryBusy = true;
    telemetryMessage = null;
    try {
      await api.setTelemetry(enabled);
      if (form) form.noTelemetry = !enabled;
      telemetryMessage = {
        text: app.server.state === "running" ? t("settings.savedRestart") : t("common.saved"),
        tone: "ok",
      };
    } catch (e) {
      telemetryMessage = { text: errorText(e), tone: "error" };
    } finally {
      telemetryBusy = false;
    }
  }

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

{#if panel === null}
  <h1>{t("common.settings")}</h1>
  {#if unread.length}
    <aside class="whats-new">
      <strong>{newLabel}</strong>
      {#if unread.includes("server-summary") && app.info}
        <ServerSummary version={app.info.versions.server} onclose={() => onview("server-summary")} />
      {/if}
      <div class="links">
        {#each tiles as [id, , label] (id)}
          {#if unread.includes(id)}
            <button onclick={() => openPanel(id)}>{t(label)} <Icon name="arrow" size={14} /></button>
          {/if}
        {/each}
      </div>
    </aside>
  {/if}
  <div class="settings-grid" aria-label={t("common.settings")}>
    {#each tiles as [id, icon, label] (id)}
      <button class={["settings-tile", { wip: id === "files" }]} onclick={() => openPanel(id)}>
        <span class="tile-icon"><Icon name={icon} size={25} /></span>
        <span>{t(label)}</span>
        {#if unread.includes(id)}<span class="new-dot" role="img" aria-label={newLabel}></span>{/if}
      </button>
    {/each}
  </div>
{:else}
  <button class="settings-back" disabled={operationBusy} onclick={() => openPanel(null)}><Icon name="arrow" size={17} /> {t("common.settings")}</button>
  {#if panel === "farm"}<FarmPanel />
  {:else if panel === "storage"}<StoragePanel current={form?.storage ?? null} onchanged={reloadAfterChange} onbusy={(value) => operationBusy = value} />
  {:else if panel === "snapshots"}<SnapshotsPanel onchanged={reloadAfterChange} onbusy={(value) => operationBusy = value} />{/if}
{/if}

{#if panel === "server"}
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
{/if}

{#if panel === "server"}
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
    <button class="primary" onclick={save} disabled={telemetryBusy || settingsBusy || backupBusy}>{t("common.save")}</button>
  {/if}
  {#if saved}
    <div class="notice {saved.tone}">{saved.text}</div>
  {/if}
</section>
{/if}

{#if panel === "files"}
<section class="placeholder">
  <Icon name="files" size={44} />
  <h2>{t("files.title")}</h2>
  <p>{t("files.wip")}</p>
</section>
{/if}

{#if panel === "updates"}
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
  <UpdatePrompt force />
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
  {#if updateCheck !== null}<AutoDownload checkingEnabled={updateCheck} />{/if}
  <button onclick={checkNow} disabled={checking || app.updating || app.updateDownloading}>{checking ? t("common.checking") : t("settings.checkNow")}</button>
  {#if updateMessage}
    <div class="notice {updateMessage.tone}">{updateMessage.text}</div>
  {/if}
</section>
{/if}

{#if panel === "backup"}
<section class="card">
  <h2>{t("backup.title")}</h2>
  <AutomaticBackup />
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
{/if}

{#if panel === "about"}
<section class="card">
  <h2>{t("telemetry.title")}</h2>
  {#if form}
    <label class="toggle">
      <span>{t("telemetry.title")}<br /><span class="small muted">{t("telemetry.hint")}</span></span>
      <input
        type="checkbox"
        checked={!form.noTelemetry}
        onchange={(event) => {
          const enabled = event.currentTarget.checked;
          event.currentTarget.checked = !form!.noTelemetry;
          toggleTelemetry(enabled);
        }}
        disabled={telemetryBusy || settingsBusy || backupBusy}
      />
    </label>
  {/if}
  {#if telemetryMessage}
    <div class="notice {telemetryMessage.tone}">{telemetryMessage.text}</div>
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
{/if}

<dialog bind:this={telemetryDialog} aria-labelledby="telemetry-title" aria-describedby="telemetry-warning">
  <h2 id="telemetry-title">{t("telemetry.warningTitle")}</h2>
  <p id="telemetry-warning">{t("telemetry.warning")}</p>
  <div class="telemetry-actions">
    <button class="danger" onclick={() => telemetryDialog?.close()}>{t("telemetry.keep")}</button>
    <button class="telemetry-disable" onclick={() => saveTelemetry(false)}>{t("telemetry.disable")}</button>
  </div>
</dialog>

<style>
  .settings-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: .75rem;
  }
  .settings-tile {
    position: relative;
    display: flex;
    align-items: flex-start;
    flex-direction: column;
    gap: .7rem;
    text-align: start;
    overflow-wrap: anywhere;
    padding: .9rem;
    background: var(--surface);
    box-shadow: var(--shadow);
    border-radius: var(--radius);
  }
  .tile-icon {
    display: grid;
    place-items: center;
    width: 42px;
    height: 42px;
    border-radius: 13px;
    background: var(--accent-soft);
    color: var(--accent-strong);
  }
  .settings-tile:nth-child(3n + 1):not(.wip) .tile-icon { background: var(--ok-soft); color: var(--ok); }
  .settings-tile:nth-child(3n) .tile-icon { background: var(--warn-soft); color: var(--warn); }
  .wip, .wip .tile-icon, .placeholder { color: var(--muted); background: var(--surface-2); }
  .placeholder { text-align: center; padding: 3rem 1rem; border-radius: var(--radius); }
  .placeholder h2 { margin: .75rem 0 .25rem; }
  .settings-back { display: flex; align-items: center; gap: .45rem; margin-bottom: .5rem; border: 0; padding-inline: 0; background: none; color: var(--accent); }
  :global([dir="ltr"]) .settings-back :global(svg), :global([dir="rtl"]) .links :global(svg) { transform: scaleX(-1); }
  .new-dot { position: absolute; inset-inline-end: 1rem; top: 1rem; width: 9px; height: 9px; background: var(--accent); border-radius: 50%; }
  .whats-new { margin: .9rem 0; background: var(--accent-soft); color: var(--accent-strong); border-radius: var(--radius); padding: .9rem 1rem; }
  .links { display: flex; gap: .3rem .9rem; flex-wrap: wrap; margin-top: .35rem; }
  .links button { font-size: .88rem; background: none; color: inherit; display: flex; gap: .35rem; align-items: center; min-height: 36px; border: none; padding: 0; }
  .settings-tile:focus-visible, .settings-back:focus-visible { outline: 3px solid var(--accent); outline-offset: 3px; }
  .settings-tile:active { border-color: var(--accent); }
  dialog {
    width: min(560px, calc(100vw - 2rem));
    box-sizing: border-box;
    padding: 2rem 1.5rem;
    border: 2px solid var(--danger);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    inset: env(safe-area-inset-top) 0 env(safe-area-inset-bottom);
    max-height: calc(100vh - env(safe-area-inset-top) - env(safe-area-inset-bottom) - 2rem);
    box-shadow: 0 12px 40px rgb(0 0 0 / 30%);
  }
  @supports (height: 100dvh) {
    dialog {
      max-height: calc(100dvh - env(safe-area-inset-top) - env(safe-area-inset-bottom) - 2rem);
    }
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 65%);
  }
  #telemetry-warning {
    font-size: 1.1rem;
    line-height: 1.6;
    margin-block: 1.5rem 2rem;
  }
  .telemetry-actions {
    display: grid;
    gap: 0.75rem;
  }
  button.telemetry-disable {
    background: #fff;
    color: #222;
    border-color: #ccc;
  }

  .update-check {
    margin-top: 0.9rem;
  }
</style>
