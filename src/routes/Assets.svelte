<script lang="ts">
  import { onMount, tick } from "svelte";
  import { editor } from "../lib/assets.svelte";
  import { t } from "../lib/i18n/index.svelte";
  import { app, formatBytes } from "../lib/state.svelte";

  let { onback }: { onback: () => void } = $props();

  let box = $state<HTMLTextAreaElement | null>(null);
  let query = $state("");
  let notFound = $state(false);
  let confirming = $state<"close" | "revert" | null>(null);

  const shown = $derived.by(() => {
    const words = editor.filter.toLowerCase().split(/\s+/).filter(Boolean);
    return editor.files.filter((f) => words.every((w) => f.name.toLowerCase().includes(w)));
  });

  onMount(() => {
    if (editor.name === null) void editor.refresh();
  });

  function close() {
    if (editor.dirty && confirming !== "close") {
      confirming = "close";
      return;
    }
    confirming = null;
    void editor.close();
  }

  function revert() {
    if (confirming !== "revert") {
      confirming = "revert";
      return;
    }
    confirming = null;
    void editor.revert();
  }

  async function find(event: SubmitEvent) {
    event.preventDefault();
    const match = editor.find(query, box?.selectionEnd ?? 0);
    notFound = match === null;
    if (!match) return;
    await tick();
    if (!box) return;
    box.focus();
    box.setSelectionRange(match.start, match.end);
    // Lines do not wrap, so the match's place follows from its line and column.
    const before = box.value.slice(0, match.start);
    const style = getComputedStyle(box);
    const line = before.split("\n").length - 1;
    const column = before.length - before.lastIndexOf("\n") - 1;
    box.scrollTop = line * parseFloat(style.lineHeight) - box.clientHeight / 3;
    box.scrollLeft = column * parseFloat(style.fontSize) * 0.6 - box.clientWidth / 3;
  }

  function turn(by: number) {
    editor.page += by;
    if (box) box.scrollTop = 0;
  }
</script>

{#if editor.name === null}
  <button class="link" onclick={onback}>‹ {t("common.settings")}</button>
  <h1>{t("files.title")}</h1>
  <p class="small">
    
    {t("files.intro")}
  </p>
  <div class="notice warn small">
    {t("files.warning")}
  </div>
  {#if editor.message}
    <div class="notice {editor.message.tone}">{editor.message.text}</div>
  {/if}
  <input type="text" placeholder={t("files.filterHint")} aria-label={t("files.filter")} bind:value={editor.filter} />
  <ul class="files">
    {#each shown as file (file.name)}
      <li>
        <button onclick={() => editor.open(file.name)} disabled={editor.busy}>
          <span class="mono grow">{file.name}</span>
          {#if file.edited}<span class="badge ok">{t("files.edited")}</span>{/if}
          <span class="small muted">{formatBytes(file.size)}</span>
        </button>
      </li>
    {:else}
      {#if !editor.busy && !editor.message}<li class="small muted">{t("files.none")}</li>{/if}
    {/each}
  </ul>
{:else}
  <button class="link" onclick={close} disabled={editor.busy}>‹ {t("files.title")}</button>
  <h1 class="mono">{editor.name}</h1>
  <form class="row" onsubmit={find}>
    <input class="grow" type="text" placeholder={t("files.find")} aria-label={t("files.findInFile")} bind:value={query} oninput={() => (notFound = false)} />
    <button type="submit" disabled={query === ""}>{t("files.next")}</button>
  </form>
  {#if notFound}<p class="small muted">{t("files.notFound")}</p>{/if}
  <textarea
    bind:this={box}
    bind:value={editor.pages[editor.page]}
    oninput={() => (editor.dirty = true)}
    readonly={editor.busy}
    wrap="off"
    spellcheck="false"
    autocapitalize="off"
    autocomplete="off"
    aria-label={t("files.contents")}
    dir="ltr"
  ></textarea>
  <div class="row pager">
    <button onclick={() => turn(-1)} disabled={editor.page === 0} aria-label={t("files.previousPage")}>‹</button>
    <span class="small muted grow">
      {t("files.page", { page: editor.page + 1, pages: editor.pages.length, line: editor.firstLine })}
    </span>
    <button onclick={() => turn(1)} disabled={editor.page >= editor.pages.length - 1} aria-label={t("files.nextPage")}>›</button>
  </div>
  {#if editor.message}
    <div class="notice {editor.message.tone}">
      {editor.message.text}
      {#if editor.message.tone === "ok" && app.server.state === "running"}{t("files.restart")}{/if}
    </div>
  {/if}
  {#if confirming}
    <div class="notice warn">
      <p>{confirming === "close" ? t("files.discardQuestion") : t("files.revertQuestion")}</p>
      <div class="row">
        <button class="danger" onclick={confirming === "close" ? close : revert}>
          {confirming === "close" ? t("files.discard") : t("files.revert")}
        </button>
        <button onclick={() => (confirming = null)}>{t("common.cancel")}</button>
      </div>
    </div>
  {:else}
    <div class="row">
      <button class="primary" onclick={() => editor.save()} disabled={editor.busy || !editor.dirty}>{t("common.save")}</button>
      <button onclick={revert} disabled={editor.busy || !editor.edited}>{t("files.revert")}</button>
    </div>
  {/if}
{/if}

<style>
  .files {
    list-style: none;
    margin: 0.75rem 0 0;
    padding: 0;
  }
  .files button {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    width: 100%;
    margin-bottom: 0.4rem;
    background: var(--surface);
    font-weight: 400;
    text-align: start;
  }
  form input {
    width: auto;
    min-width: 0;
  }
  textarea {
    display: block;
    width: 100%;
    height: 55vh;
    margin: 0.6rem 0;
    padding: 0.6rem;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    color: var(--text);
    font-family: var(--mono);
    font-size: 13px;
    line-height: 20px;
    resize: vertical;
  }
  .pager {
    margin-bottom: 0.75rem;
    text-align: center;
  }
</style>
