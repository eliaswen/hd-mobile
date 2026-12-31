<script lang="ts">
  import { onDestroy } from "svelte";
  import { errorText } from "../api";
  import { farms, farmManagementAllowed, type FarmState } from "../farms";
  import { t } from "../i18n/index.svelte";
  import { app } from "../state.svelte";

  let { compact = false }: { compact?: boolean } = $props();
  let farmState = $state<FarmState | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let label = $state("");
  let mode = $state<"create" | "duplicate" | "rename" | null>(null);
  let target = $state<string | null>(null);
  let alive = true;
  let loadPromise: Promise<void> | null = null;
  let refreshPending = false;
  let previousServerState = app.server.state;
  onDestroy(() => { alive = false; });
  const running = $derived(app.server.state !== "stopped");
  const canManage = $derived(farmManagementAllowed(app.server.state));
  const selected = $derived(farmState?.farms.find((farm) => farm.id === farmState?.selected));

  $effect(() => {
    const current = app.server.state;
    if (previousServerState !== "stopped" && current === "stopped" && app.setup?.records.resources) void load();
    previousServerState = current;
  });

  $effect(() => {
    if (app.setup?.records.resources) void load();
  });

  function load(): Promise<void> {
    if (loadPromise) {
      refreshPending = true;
      return loadPromise;
    }
    loadPromise = (async () => {
      do {
        refreshPending = false;
        try {
          const next = await farms.list();
          if (alive) farmState = next;
        } catch (e) {
          if (alive) error = errorText(e);
        }
      } while (alive && refreshPending);
    })().finally(() => { loadPromise = null; });
    return loadPromise;
  }

  function begin(next: "create" | "duplicate" | "rename", farm?: string) {
    mode = next;
    target = farm ?? null;
    label = next === "rename" ? (farmState?.farms.find((item) => item.id === farm)?.label ?? "") : "";
    error = null;
  }

  async function perform(action: () => Promise<FarmState>) {
    if (busy) return;
    busy = true;
    error = null;
    try {
      farmState = await action();
      mode = null;
      label = "";
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  function submit() {
    const value = label.trim();
    if (!value || busy || !canManage) return;
    if (mode === "create") void perform(() => farms.create(value));
    else if (mode === "duplicate" && target) void perform(() => farms.duplicate(target!, value));
    else if (mode === "rename" && target) void perform(() => farms.rename(target!, value));
  }

  function closeMenu(event: MouseEvent) {
    (event.currentTarget as HTMLButtonElement).closest("details")?.removeAttribute("open");
  }

  function archive(id: string, archived: boolean) {
    if (!archived || window.confirm(t("farm.confirmArchive"))) {
      void perform(() => farms.archive(id, archived));
    }
  }
</script>

<section class="card farms" aria-labelledby="farm-title">
  <div class="heading">
    <h2 id="farm-title">{t("farm.title")}</h2>
    {#if farmState}<span class="storage">{t("farm.storage", { storage: farmState.storage === "sqlite" ? "SQLite" : "JSON" })}</span>{/if}
  </div>

  {#if selected}
    <div class="selected">
      <div class="selected-copy">
        <span class="eyebrow">{t("farm.selected")}</span>
        <strong>{selected.label || selected.name || t("farm.default")}</strong>
        <span class="level">{t("farm.level", { level: selected.level })}</span>
        {#if running}<span class="live">{t("farm.live")}</span>{/if}
        <div class="stats">
          <span><b>{selected.coins.toLocaleString()}</b><small>{t("farm.coins")}</small></span>
          <span><b>{selected.diamonds.toLocaleString()}</b><small>{t("farm.diamonds")}</small></span>
        </div>
      </div>
      <svg class="farm-art" viewBox="0 0 120 100" fill="none" aria-hidden="true">
        <circle cx="86" cy="23" r="11" fill="#e6b958" />
        <path d="M0 65 Q30 34 61 62 Q89 38 120 57 V100 H0Z" fill="#83ad91" />
        <path d="M0 75 Q31 53 60 75 Q92 50 120 68 V100 H0Z" fill="#418d7e" />
        <path d="M0 90 Q33 68 61 91 M28 100 Q57 73 90 81 M74 100 Q94 80 120 81" stroke="#c5dbb9" stroke-width="3" opacity=".8" />
        <path d="M29 64 V48 L43 38 L57 48 V65Z" fill="#f5ebcf" /><path d="M25 49 L43 35 L61 49" stroke="#266b62" stroke-width="4" stroke-linejoin="round" /><path d="M39 64 V53 H47 V64" fill="#266b62" />
      </svg>
    </div>
  {:else if farmState}
    <div class="selected default-farm">
      <strong>{t("farm.default")}</strong><span class="tag">{t("farm.selected")}</span>
      {#if running}<span class="live">{t("farm.live")}</span>{/if}
    </div>
    {#if !compact}<p class="empty">{t("farm.empty")}</p>{/if}
  {:else if error && compact}
    <p class="notice error small">{error}</p>
  {:else if !error}
    <p class="empty">{t("common.checking")}</p>
  {/if}

  {#if compact}
    <!-- Home deliberately shows only the current farm. -->
  {:else}
  {#if farmState?.farms.length}
    <ul>
      {#each farmState.farms as farm (farm.id)}
        <li class={{ archived: farm.archived }}>
          <div class="farm-name">
            <strong>{farm.label || farm.name || t("farm.default")}</strong>
            {#if farm.id === farmState.selected}<span class="tag">{t("farm.selected")}</span>{/if}
            {#if farm.archived}<span class="tag">{t("farm.archive")}</span>{/if}
          </div>
          <div class="actions">
            {#if farm.id !== farmState.selected && !farm.archived}
              <button class="quiet" disabled={busy || !canManage} onclick={() => void perform(() => farms.select(farm.id))}>{t("farm.switch")}</button>
            {/if}
            <details class="farm-menu">
              <summary aria-label={`${t("farm.duplicate")} / ${t("farm.rename")}: ${farm.label || farm.name || t("farm.default")}`}><span aria-hidden="true">⋯</span></summary>
              <div class="menu-items">
                <button class="quiet" disabled={busy || !canManage} onclick={(event) => { closeMenu(event); begin("duplicate", farm.id); }}>{t("farm.duplicate")}</button>
                <button class="quiet" disabled={busy || !canManage} onclick={(event) => { closeMenu(event); begin("rename", farm.id); }}>{t("farm.rename")}</button>
                {#if farm.id !== farmState.selected}
                  <button class="quiet" disabled={busy || !canManage} onclick={(event) => { closeMenu(event); archive(farm.id, !farm.archived); }}>
                    {farm.archived ? t("farm.unarchive") : t("farm.archive")}
                  </button>
                {/if}
              </div>
            </details>
          </div>
        </li>
      {/each}
    </ul>
  {/if}

  {#if mode}
    <form class="editor" onsubmit={(event) => { event.preventDefault(); submit(); }}>
      <label for="farm-label">{t("farm.name")}</label>
      <div class="editor-row">
        <input id="farm-label" bind:value={label} maxlength="80" autocomplete="off" disabled={busy} />
        <button disabled={busy || !label.trim() || !canManage}>{mode === "create" ? t("farm.add") : t("common.save")}</button>
        <button type="button" class="quiet" disabled={busy} onclick={() => { mode = null; }}>{t("common.cancel")}</button>
      </div>
    </form>
  {:else}
    <button class="create" disabled={busy || !canManage} onclick={() => begin("create")}>{t("farm.create")}</button>
  {/if}
  {#if running}<p class="hint">{t("common.stopServerFirst")}</p>{/if}
  {#if error}<p class="notice error small">{error}</p>{/if}
  {/if}
</section>

<style>
  .farms { min-width: 0; }
  .heading, .farm-name, .actions, .editor-row { display: flex; align-items: center; gap: .45rem; }
  .heading { justify-content: space-between; }
  h2 { margin: 0; }
  .storage, .level, .hint, .empty { color: var(--muted); font-size: .82rem; }
  .selected { position: relative; overflow: hidden; display: flex; justify-content: space-between; gap: .5rem; margin: .85rem 0; padding: 1rem; border: 1px solid var(--border); border-radius: 1rem; background: var(--accent-soft); }
  .selected-copy { min-width: 0; position: relative; z-index: 1; }
  .selected-copy > strong { display: block; font-size: 1.12rem; overflow-wrap: anywhere; }
  .eyebrow { display: block; color: var(--accent-strong); font-size: .68rem; font-weight: 800; letter-spacing: .07em; text-transform: uppercase; margin-bottom: .2rem; }
  .farm-art { align-self: end; flex: 0 0 36%; width: 36%; max-width: 130px; border-radius: .75rem; }
  .level { display: block; margin-top: .15rem; }
  .live { display: block; margin-top: .2rem; color: var(--muted); font-size: .76rem; }
  .stats { display: flex; flex-wrap: wrap; gap: .5rem 1.4rem; margin-top: .75rem; }
  .stats span { display: grid; gap: .1rem; }
  .stats b { font-size: .98rem; font-variant-numeric: tabular-nums; }
  .stats small { color: var(--muted); font-size: .72rem; }
  ul { list-style: none; padding: 0; margin: .55rem 0; }
  li { display: flex; align-items: center; justify-content: space-between; gap: .5rem; border-top: 1px solid var(--border); padding: .5rem 0; }
  li.archived { opacity: .7; }
  .farm-name { flex-wrap: wrap; min-width: 0; }
  .farm-name strong { max-width: 100%; overflow-wrap: anywhere; }
  .tag { border-radius: 1rem; padding: .15rem .5rem; color: var(--accent-strong); background: var(--accent-soft); font-size: .7rem; }
  .actions { flex-shrink: 0; }
  .farm-menu { position: relative; }
  .farm-menu summary { display: grid; place-items: center; list-style: none; border: 1px solid var(--border); border-radius: 10px; min-width: 44px; min-height: 44px; padding: 0; font-size: 1.35rem; background: var(--surface-2); }
  .farm-menu summary::-webkit-details-marker { display: none; }
  .menu-items { position: absolute; z-index: 2; inset-inline-end: 0; top: calc(100% + .25rem); display: grid; min-width: 10rem; padding: .35rem; border: 1px solid var(--border); border-radius: .8rem; background: var(--surface); box-shadow: 0 6px 24px rgb(0 0 0 / 18%); }
  .menu-items button { text-align: start; border: 0; background: transparent; }
  .quiet { padding-inline: .7rem; font-size: .82rem; }
  .create { width: 100%; margin-top: .25rem; border-color: var(--accent); color: var(--accent-strong); background: var(--accent-soft); }
  .editor { margin-top: .65rem; }
  label { display: block; margin-bottom: .3rem; font-size: .84rem; }
  .editor-row { flex-wrap: wrap; }
  input { flex: 1 1 8rem; min-width: 0; }
  .hint { margin-bottom: 0; }
  @media (max-width: 340px) { li { flex-wrap: wrap; } .actions { margin-inline-start: auto; } .farm-art { flex-basis: 30%; width: 30%; } }
</style>
