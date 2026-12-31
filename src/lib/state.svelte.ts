// App-wide reactive state, fed by commands and the Rust side's events.
import { listen } from "@tauri-apps/api/event";
import {
  api,
  errorText,
  type AppInfo,
  type GameView,
  type LogLine,
  type ProgressEvent,
  type Release,
  type ServerStatus,
  type SetupView,
  type UpdateOutcome,
} from "./api";
import { i18n } from "./i18n/index.svelte";
import { shouldAutoDownload } from "./update-preferences";

const SKIPPED_UPDATE_KEY = "skipped-update-version";

/** Lines the UI keeps; the Rust ring holds the same number. */
const LOG_LIMIT = 5000;

class AppState {
  info = $state<AppInfo | null>(null);
  /** A 32-bit ARM device: patching the game for it is experimental. */
  armv7Only = $derived.by(() => {
    const abis = this.info?.deviceAbis ?? [];
    return abis.includes("armeabi-v7a") && !abis.includes("arm64-v8a") && !abis.includes("x86");
  });
  setup = $state<SetupView | null>(null);
  game = $state<GameView | null>(null);
  gameError = $state<string | null>(null);
  server = $state<ServerStatus>({
    state: "stopped",
    idleMinutes: null,
    connections: null,
    lastActivity: null,
    idleStopIn: null,
  });
  logs = $state<LogLine[]>([]);
  progress = $state<ProgressEvent[]>([]);
  loadError = $state<string | null>(null);
  /** The newer release found by the last check, if any. */
  update = $state<Release | null>(null);
  updateDismissed = $state(false);
  skippedUpdateVersion = $state<string | null>(null);
  /** The update is being downloaded or installed. Kept here: it outlives a tab change. */
  updating = $state(false);
  updateDownloading = $state(false);
  updateReady = $state(false);
  updateOutcome = $state<UpdateOutcome | null>(null);
  #started = false;

  async start() {
    if (this.#started) return;
    this.#started = true;
    this.skippedUpdateVersion = localStorage.getItem(SKIPPED_UPDATE_KEY);
    this.updateDismissed = false;
    await listen<ServerStatus>("server-status", (e) => {
      this.server = e.payload;
    });
    await listen<LogLine[]>("log-lines", (e) => this.#addLogs(e.payload));
    await listen<ProgressEvent>("setup-progress", (e) => this.#addProgress(e.payload));
    await listen("update-cleaned", () => { this.updateReady = false; });
    // Coming back from the installer, the uninstall dialog or Settings.
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "visible") void this.refresh();
    });
    try {
      this.info = await api.appInfo();
      this.server = await api.serverStatus();
      this.#addLogs(await api.logsSince(0));
    } catch (error) {
      this.loadError = errorText(error);
    }
    await this.refresh();
    try {
      await this.checkUpdate(true);
    } catch {
      // Being offline is fine; the reason is in the log.
    }
  }

  dismissUpdate(skipVersion = false) {
    if (skipVersion && this.update) {
      if (this.updateDownloading) void api.cancelUpdateDownload();
      this.skippedUpdateVersion = this.update.version;
      localStorage.setItem(SKIPPED_UPDATE_KEY, this.update.version);
    }
    this.updateDismissed = true;
  }

  /** Automatic checks respect the setting; the user's own always run. */
  async checkUpdate(automatic: boolean) {
    if (!automatic) this.updateDismissed = true;
    this.update = await api.checkUpdate(automatic);
    this.updateOutcome = null;
    this.updateReady = false;
    if (!this.update?.apk || !this.info?.isAndroid || this.updateDownloading || this.updating) return;
    const version = this.update.version;
    this.updateReady = await api.updateReady();
    if (automatic && !this.updateReady && shouldAutoDownload({
      enabled: await api.getAutoDownload(), checking: await api.getUpdateCheck(), android: this.info.isAndroid,
      version, skipped: this.skippedUpdateVersion, hasApk: true,
    })) {
      void this.downloadUpdate(version);
    }
  }

  async downloadUpdate(version: string) {
    this.updateDownloading = true;
    this.progress = this.progress.filter((e) => e.task !== "update");
    try {
      const ready = await api.downloadUpdate();
      if (this.update?.version === version) this.updateReady = ready;
    } catch (error) {
      this.updateOutcome = { kind: "failed", error: { message: null, detail: errorText(error) } };
    } finally {
      this.updateDownloading = false;
      this.progress = this.progress.filter((e) => e.task !== "update");
    }
  }

  async installUpdate() {
    this.updating = true;
    this.updateOutcome = null;
    this.progress = this.progress.filter((e) => e.task !== "update");
    try {
      this.updateOutcome = await api.installUpdate();
    } catch (error) {
      this.updateOutcome = { kind: "failed", error: { message: null, detail: errorText(error) } };
    } finally {
      this.updating = false;
      this.progress = this.progress.filter((e) => e.task !== "update");
    }
  }

  async refresh() {
    try {
      this.setup = await api.setupState();
    } catch (error) {
      this.loadError = errorText(error);
    }
    await this.refreshGame();
  }

  async refreshGame() {
    try {
      this.game = await api.gameStatus();
      this.gameError = null;
    } catch (error) {
      this.gameError = errorText(error);
    }
  }

  clearProgress() {
    this.progress = [];
  }

  #addLogs(lines: LogLine[]) {
    if (lines.length === 0) return;
    const last = this.logs.at(-1)?.seq ?? -1;
    const fresh = lines.filter((l) => l.seq > last);
    if (fresh.length === 0) return;
    const next = this.logs.concat(fresh);
    this.logs = next.length > LOG_LIMIT ? next.slice(next.length - LOG_LIMIT) : next;
  }

  #addProgress(event: ProgressEvent) {
    // Entries replace the previous entry of the same task: it is a counter.
    const last = this.progress.at(-1);
    if (event.kind === "entry" && last?.kind === "entry" && last.task === event.task) {
      this.progress = [...this.progress.slice(0, -1), event];
    } else {
      this.progress = [...this.progress.slice(-200), event];
    }
  }
}

export const app = new AppState();

const formats = $derived({
  time: new Intl.DateTimeFormat(i18n.formatTag, { timeStyle: "medium" }),
  date: new Intl.DateTimeFormat(i18n.formatTag, { dateStyle: "medium", timeStyle: "short" }),
  size: new Intl.NumberFormat(i18n.formatTag, { minimumFractionDigits: 1, maximumFractionDigits: 1 }),
  ago: new Intl.RelativeTimeFormat(i18n.formatTag, { style: "narrow" }),
});

export function formatTime(millis: number): string {
  return formats.time.format(millis);
}

export function formatDate(millis: number): string {
  return formats.date.format(millis);
}

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KiB", "MiB", "GiB"];
  let v = n / 1024;
  let u = 0;
  while (v >= 1024 && u < units.length - 1) {
    v /= 1024;
    u++;
  }
  return `${formats.size.format(v)} ${units[u]}`;
}

export function ago(millis: number, now: number): string {
  const s = Math.max(0, Math.round((now - millis) / 1000));
  if (s < 60) return formats.ago.format(-s, "second");
  const m = Math.round(s / 60);
  if (m < 60) return formats.ago.format(-m, "minute");
  return formats.ago.format(-Math.round(m / 60), "hour");
}
