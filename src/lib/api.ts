// Typed wrappers around the Rust commands. The types mirror the serde
// output of src-tauri/src; keep them in step.
import { invoke } from "@tauri-apps/api/core";
import type { MessageKey } from "./i18n/en";
import { t, type Params } from "./i18n/index.svelte";

type RustKey<K> = K extends `message.${infer Name}` ? Name : never;
/** A text to translate: a `message.` key and its values. */
export type Message = { key: RustKey<MessageKey> } & Params;

/** Why something failed; `detail` is technical and in English. */
export interface Failure {
  message: Message | null;
  detail: string | null;
}

export type Step = "pick" | "resources" | "patch" | "install" | "done";

export interface PickedApk {
  fileName: string;
  size: number;
  abis: string[];
  pickedAt: number;
}
export interface ResourcesRecord {
  appVersion: string;
  dumperVersion: string;
  apkSha256: string;
  files: number;
  at: number;
}
export interface PatchRecord {
  appVersion: string;
  patcherVersion: string;
  certificateSha256: string;
  serverKey: string;
  abis: string[];
  package: string;
  at: number;
}
export interface InstallRecord {
  patcherVersion: string;
  certificateSha256: string;
  at: number;
}
export interface SetupView {
  step: Step;
  records: {
    apk: PickedApk | null;
    resources: ResourcesRecord | null;
    patch: PatchRecord | null;
    install: InstallRecord | null;
  };
  files: { pickedApk: boolean; patchedApk: boolean; resources: boolean; clientAssets: boolean };
  outdated: { resources: boolean; patch: boolean };
  serverRunning: boolean;
}

export type ApkVerdict =
  | { kind: "notHayDay"; reason: string }
  | { kind: "unsupported"; libraries: string[] }
  | { kind: "noDeviceAbi"; apkAbis: string[]; deviceAbis: string[] }
  | { kind: "supported"; abis: string[] };

export type PickOutcome = { kind: "cancelled" } | { kind: "checked"; verdict: ApkVerdict };

export type ProgressEvent = { task: string } & (
  | { kind: "step"; index: number; total: number; title: string }
  | { kind: "report"; message: Message }
  | { kind: "message"; text: string }
  | { kind: "entry"; done: number; total: number; name: string }
  | { kind: "done"; text: string; millis: number }
);

export type GameStatus = "missing" | "patched" | "original" | "foreign";

export type InstallOutcome =
  | { kind: "needsUninstall"; status: GameStatus }
  | { kind: "needsPermission" }
  | { kind: "installed"; record: InstallRecord }
  | { kind: "cancelled" }
  | { kind: "failed"; error: Failure };

export interface GameView {
  status: GameStatus;
  versionName: string | null;
  certificate: string | null;
}

export type ServerStatus = {
  connections: number | null;
  lastActivity: number | null;
  idleStopIn: number | null;
} & (
  | { state: "stopped"; idleMinutes: number | null }
  | { state: "starting" }
  | { state: "running"; since: number; http: string; game: string }
  | { state: "stopping" }
  | { state: "failed"; error: Failure }
);

export type LogLevel = "error" | "warn" | "info" | "debug" | "trace";

export type Storage = "file" | "sqlite";

export interface ServerSettings {
  storage: Storage;
  idleStopMinutes: number | null;
  captures: boolean;
  noTelemetry: boolean;
  logLevel: LogLevel;
  cash: number | null;
  diamonds: number | null;
  devFriends: boolean;
  kickOnDesync: boolean;
  launchGame: boolean;
}

/** A release of hd-mobile newer than this build. */
export interface Release {
  version: string;
  url: string;
  /** Null when the app cannot install it itself. */
  apk: { size: number; downloadSize: number } | null;
}

export type UpdateOutcome =
  | { kind: "needsPermission" }
  | { kind: "installed" }
  | { kind: "cancelled" }
  | { kind: "failed"; error: Failure };

/** A game file the editor can open. */
export interface AssetFile {
  name: string;
  size: number;
  edited: boolean;
}

export interface LogLine {
  seq: number;
  time: number;
  level: LogLevel;
  target: string;
  message: string;
}

export interface DeviceInfo {
  manufacturer: string;
  brand: string;
  sdkInt: number;
  xiaomiOs: string | null;
  /** Package name of the default browser, or null when Android would ask. */
  defaultBrowser: string | null;
}

export interface AppInfo {
  versions: { app: string; patcher: string; dumper: string; server: string };
  isAndroid: boolean;
  deviceAbis: string[];
  deviceAbisError: string | null;
  device: DeviceInfo | null;
  settingsError: string | null;
}

export interface BackupContents {
  keystore: boolean;
  serverKey: boolean;
  accounts: number;
}

export type BackupPick = { kind: "cancelled" } | { kind: "picked"; encrypted: boolean };

export function messageText(message: Message): string {
  return t(`message.${message.key}`, message);
}

export function failureText({ message, detail }: Failure): string {
  if (!message) return detail ?? "";
  return detail ? `${messageText(message)} (${detail})` : messageText(message);
}

function isFailure(error: unknown): error is Failure {
  return typeof error === "object" && error !== null && "message" in error && "detail" in error;
}

/** A failed command's message: the app's own commands reject with a [`Failure`]. */
export function errorText(error: unknown): string {
  if (isFailure(error)) return failureText(error);
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return String(error);
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  setupState: () => invoke<SetupView>("setup_state"),
  redoStep: (step: Step) => invoke<SetupView>("redo_step", { step }),
  pickApk: () => invoke<PickOutcome>("pick_apk"),
  runResources: () => invoke<ResourcesRecord>("run_resources"),
  runPatch: () => invoke<PatchRecord>("run_patch"),
  installGame: () => invoke<InstallOutcome>("install_game"),
  cancelInstall: () => invoke<void>("cancel_install"),
  requestUninstall: () => invoke<void>("request_uninstall"),
  installPermission: () => invoke<boolean>("install_permission"),
  openInstallPermission: () => invoke<void>("open_install_permission"),
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  gameStatus: () => invoke<GameView>("game_status"),
  serverStart: () =>
    invoke<void>("server_start", {
      notification: {
        channel: t("notification.channel"),
        title: t("notification.title"),
        starting: t("notification.starting"),
        // Rust fills in the address.
        listening: t("notification.listening"),
      },
    }),
  serverStop: () => invoke<void>("server_stop"),
  launchGame: () => invoke<void>("launch_game"),
  serverStatus: () => invoke<ServerStatus>("server_status"),
  setTelemetry: (enabled: boolean) => invoke<void>("set_telemetry", { enabled }),
  getSettings: () => invoke<ServerSettings>("get_settings"),
  updateSettings: (server: ServerSettings) => invoke<ServerSettings>("update_settings", { server }),
  getUpdateCheck: () => invoke<boolean>("get_update_check"),
  setUpdateCheck: (enabled: boolean) => invoke<void>("set_update_check", { enabled }),
  getAutoDownload: () => invoke<boolean>("get_auto_download"),
  setAutoDownload: (enabled: boolean) => invoke<void>("set_auto_download", { enabled }),
  updateReady: () => invoke<boolean>("update_ready"),
  downloadUpdate: () => invoke<boolean>("download_update"),
  cancelUpdateDownload: () => invoke<void>("cancel_update_download"),
  checkUpdate: (automatic: boolean) => invoke<Release | null>("check_update", { automatic }),
  serverReleaseNotes: () => invoke<string>("server_release_notes"),
  installUpdate: () => invoke<UpdateOutcome>("install_update"),
  listAssets: () => invoke<AssetFile[]>("list_assets"),
  readAsset: (name: string) => invoke<{ text: string; edited: boolean }>("read_asset", { name }),
  saveAsset: (name: string, text: string) => invoke<boolean>("save_asset", { name, text }),
  revertAsset: (name: string) => invoke<{ text: string; edited: boolean }>("revert_asset", { name }),
  logsSince: (from: number) => invoke<LogLine[]>("logs_since", { from }),
  exportLogs: () => invoke<boolean>("export_logs"),
  backupExport: (passphrase: string | null) =>
    invoke<BackupContents | null>("backup_export", { passphrase }),
  backupPick: () => invoke<BackupPick>("backup_pick"),
  backupImport: (passphrase: string | null) =>
    invoke<BackupContents>("backup_import", { passphrase }),
  backupDiscard: () => invoke<void>("backup_discard"),
};
