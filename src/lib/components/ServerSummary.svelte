<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorText } from "../api";
  import { t } from "../i18n/index.svelte";
  import { serverSummary } from "../server-summary";

  let { version, onclose }: { version: string; onclose: () => void } = $props();
  let summary = $state("");
  let error = $state<string | null>(null);
  let loading = $state(false);
  const cacheKey = $derived(`hd-mobile.server-summary.${version}`);
  const url = $derived(`https://github.com/eliaswen/hd-server/releases/tag/${version}`);

  async function load() {
    loading = true;
    error = null;
    try {
      summary = serverSummary(await api.serverReleaseNotes());
      if (summary) {
        try { localStorage.setItem(cacheKey, summary); } catch { /* session only */ }
      }
    } catch (e) {
      error = errorText(e);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    try { summary = localStorage.getItem(cacheKey) ?? ""; } catch { /* storage unavailable */ }
    if (!summary) void load();
  });
</script>

{#snippet inline(text: string)}
  {#each text.split(/(`[^`]+`|\*\*[^*]+\*\*)/) as part, index (index)}
    {#if part.startsWith("`")}<code>{part.slice(1, -1)}</code>
    {:else if part.startsWith("**")}<strong>{part.slice(2, -2)}</strong>
    {:else}{part}{/if}
  {/each}
{/snippet}

<section class="server-summary" aria-label={t("farm.serverVersion", { version })}>
  <h2>hd-server {version}</h2>
  {#if loading}<p role="status">{t("common.checking")}</p>{/if}
  {#if summary}
    <div class="summary" dir="auto">
      {#each summary.split(/\n\s*\n/) as paragraph, index (index)}
        {#if paragraph.startsWith("- ")}
          <ul>{#each paragraph.split(/\n(?=- )/) as item, itemIndex (itemIndex)}<li>{@render inline(item.slice(2))}</li>{/each}</ul>
        {:else if paragraph.startsWith("_") && paragraph.endsWith("_")}
          <p><em>{@render inline(paragraph.slice(1, -1))}</em></p>
        {:else}<p>{@render inline(paragraph)}</p>{/if}
      {/each}
    </div>
  {/if}
  {#if error}<p class="small" role="status">{error}</p>{/if}
  <div class="row">
    <button class="link" onclick={() => api.openUrl(url).catch((e) => error = errorText(e))}>{t("update.github")}</button>
    {#if !summary && !loading}<button class="link" onclick={load}>{t("settings.checkNow")}</button>{/if}
    <button class="link" onclick={onclose}>{t("common.close")}</button>
  </div>
</section>

<style>
  h2 { font-size: 1rem; margin: .65rem 0; }
  .summary { overflow-wrap: anywhere; line-height: 1.5; }
  .summary p { white-space: pre-wrap; }
  ul { padding-inline-start: 1.25rem; }
  li + li { margin-top: .5rem; }
  .row { margin-top: .6rem; }
  .server-summary { margin-bottom: .75rem; }
</style>
