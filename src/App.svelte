<script lang="ts">
  import { onMount } from "svelte";
  import { app } from "./lib/state.svelte";
  import Home from "./routes/Home.svelte";
  import Setup from "./routes/Setup.svelte";
  import Logs from "./routes/Logs.svelte";
  import Settings from "./routes/Settings.svelte";
  import { highlightsFor, highlightsKey, markViewed, type Highlights } from "./lib/highlights";
  import Icon from "./lib/components/Icon.svelte";
  import UpdatePrompt from "./lib/components/UpdatePrompt.svelte";
  import { t } from "./lib/i18n/index.svelte";
  import icon from "../assets/icon.svg";

  type Tab = "home" | "setup" | "logs" | "settings";
  const tabs = $derived<{ id: Tab; label: string }[]>([
    { id: "home", label: t("app.home") },
    { id: "setup", label: t("app.setup") },
    { id: "logs", label: t("app.log") },
    { id: "settings", label: t("common.settings") },
  ]);

  let tab = $state<Tab>("home");
  let highlights = $state<Highlights | null>(null);

  function remember(next: Highlights) {
    highlights = next;
    try { localStorage.setItem(highlightsKey, JSON.stringify(next)); } catch { /* session only */ }
  }
  $effect(() => {
    if (!app.info || !app.setup || highlights) return;
    let saved = null;
    try { saved = localStorage.getItem(highlightsKey); } catch { /* storage unavailable */ }
    const records = app.setup.records;
    remember(highlightsFor(app.info.versions.app, saved, records.resources?.appVersion || records.patch?.appVersion, app.info.versions.server));
  });
  function viewed(id: string) {
    if (highlights?.unread.includes(id)) remember(markViewed(highlights, id));
  }
  let chosen = false;

  onMount(() => {
    void app.start();
  });

  // Open the wizard first until setup is done, unless the user picked a tab.
  $effect(() => {
    if (!chosen && app.setup) {
      tab = app.setup.step === "done" ? "home" : "setup";
    }
  });

  function go(next: Tab) {
    chosen = true;
    tab = next;
    window.scrollTo(0, 0);
  }
</script>

<div class="shell">
  <header>
    <img class="logo" src={icon} alt="" />
    <span class="title">hd-mobile</span>
    {#if app.server.state === "running"}
      <span class="badge ok">{t("app.serverOn")}</span>
    {/if}
  </header>

  <main>
    {#if app.loadError}
      <div class="notice error">{app.loadError}</div>
    {/if}
    {#if app.info?.settingsError}
      <div class="notice error">
        {t("app.settingsError", { error: app.info.settingsError })}
      </div>
    {/if}
    {#if tab === "home"}
      <Home onsetup={() => go("setup")} />
    {:else if tab === "setup"}
      <Setup ondone={() => go("home")} onsettings={() => go("settings")} />
    {:else if tab === "logs"}
      <Logs />
    {:else}
      <Settings unread={highlights?.unread ?? []} onview={viewed} />
    {/if}
  </main>

  <UpdatePrompt modal />

  <nav>
    {#each tabs as item (item.id)}
      <button class={{ active: tab === item.id }} onclick={() => go(item.id)} aria-current={tab === item.id ? "page" : undefined}>
        <span class="tab-icon">
          <Icon name={item.id} />
          {#if item.id === "setup" && app.setup && app.setup.step !== "done"}
            <span class="dot" aria-label={t("app.unfinished")}></span>
          {:else if item.id === "settings" && highlights?.unread.length}
            <span class="dot new" role="img" aria-label={t("settings.newIn", { version: highlights.version })}></span>
          {/if}
        </span>
        <span class="tab-label">{item.label}</span>
      </button>
    {/each}
  </nav>
</div>

<style>
  .shell {
    display: flex;
    flex-direction: column;
    min-height: 100vh;
  }
  header {
    position: sticky;
    top: 0;
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: calc(env(safe-area-inset-top) + 0.8rem) 1rem 0.8rem;
    background: var(--bg);
    border-bottom: 1px solid var(--border);
  }
  .logo {
    width: 28px;
    height: 28px;
  }
  .title {
    font-weight: 700;
    flex: 1;
  }
  main {
    flex: 1;
    padding: 1rem 1rem 6rem;
    max-width: 640px;
    width: 100%;
    margin: 0 auto;
  }
  nav {
    position: fixed;
    bottom: 0;
    left: 0;
    right: 0;
    display: flex;
    background: var(--surface);
    border-top: 1px solid var(--border);
    padding-bottom: env(safe-area-inset-bottom);
  }
  nav button {
    flex: 1;
    border: none;
    background: none;
    border-radius: 0;
    color: var(--muted);
    font-weight: 600;
    font-size: 0.75rem;
    padding: 0.5rem 0.25rem 0.55rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.15rem;
  }
  .tab-icon {
    position: relative;
    display: grid;
    place-items: center;
    width: 56px;
    height: 30px;
    border-radius: 999px;
    transition: background 120ms ease;
  }
  nav button.active {
    color: var(--accent);
  }
  nav button.active .tab-icon {
    background: var(--accent-soft);
  }
  .dot.new { background: var(--accent); box-shadow: 0 0 0 2px var(--bg); }
  .dot {
    position: absolute;
    top: 3px;
    inset-inline-end: 14px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--warn);
  }
</style>
