// The game file editor's state. It outlives the screen, so switching tabs
// keeps unsaved changes.
import { api, errorText, type AssetFile } from "./api";
import { t } from "./i18n/index.svelte";

/** Lines per page: a phone's text box is slow with a whole 500 KB table. */
const PAGE_LINES = 500;

function paginate(text: string): string[] {
  const lines = text.split("\n");
  const pages: string[] = [];
  for (let i = 0; i < lines.length; i += PAGE_LINES) {
    pages.push(lines.slice(i, i + PAGE_LINES).join("\n"));
  }
  return pages;
}

class AssetEditor {
  files = $state<AssetFile[]>([]);
  filter = $state("");
  /** The open file, or null while the list shows. */
  name = $state<string | null>(null);
  edited = $state(false);
  dirty = $state(false);
  pages = $state<string[]>([]);
  page = $state(0);
  busy = $state(false);
  message = $state<{ text: string; tone: string } | null>(null);
  /** The file's line number of the page's first line. */
  firstLine = $derived(this.pages.slice(0, this.page).reduce((n, p) => n + p.split("\n").length, 1));

  async #run(task: () => Promise<void>) {
    if (this.busy) return;
    this.busy = true;
    this.message = null;
    try {
      await task();
    } catch (e) {
      this.message = { text: errorText(e), tone: "error" };
    } finally {
      this.busy = false;
    }
  }

  #show(text: string, edited: boolean) {
    this.pages = paginate(text);
    this.page = Math.min(this.page, this.pages.length - 1);
    this.edited = edited;
    this.dirty = false;
  }

  refresh() {
    return this.#run(async () => {
      this.files = await api.listAssets();
    });
  }

  open(name: string) {
    return this.#run(async () => {
      const file = await api.readAsset(name);
      this.page = 0;
      this.#show(file.text, file.edited);
      this.name = name;
    });
  }

  save() {
    return this.#run(async () => {
      if (this.name === null) return;
      this.edited = await api.saveAsset(this.name, this.pages.join("\n"));
      this.dirty = false;
      this.message = { text: this.edited ? t("common.saved") : t("files.savedSame"), tone: "ok" };
    });
  }

  revert() {
    return this.#run(async () => {
      if (this.name === null) return;
      const file = await api.revertAsset(this.name);
      this.#show(file.text, file.edited);
      this.message = { text: t("files.reverted"), tone: "ok" };
    });
  }

  /** Close the file, dropping unsaved changes. */
  close() {
    this.name = null;
    this.pages = [];
    this.dirty = false;
    return this.refresh();
  }

  /** Go to the next match after `from` on this page, wrapping around. */
  find(query: string, from: number): { start: number; end: number } | null {
    if (query === "") return null;
    const pattern = new RegExp(query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "gi");
    const count = this.pages.length;
    for (let i = 0; i <= count; i++) {
      const page = (this.page + i) % count;
      pattern.lastIndex = i === 0 ? from : 0;
      const match = pattern.exec(this.pages[page]);
      if (match) {
        this.page = page;
        return { start: match.index, end: match.index + match[0].length };
      }
    }
    return null;
  }
}

export const editor = new AssetEditor();
