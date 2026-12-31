import { invoke } from "@tauri-apps/api/core";
import type { BackupContents, Storage } from "./api";
import type { FarmState } from "./farms";

export interface SnapshotSettings { enabled: boolean; retention: number; maxBytes: number }
export interface SnapshotInfo { id: string; created: number; reason: "manual" | "stop" | "preRestore" | "preMigration"; sizeBytes: number; contents: BackupContents }
export interface SnapshotStatus { lastCompleted: SnapshotInfo | null; lastError: string | null }
export interface StorageBreakdown {
  totalBytes: number;
  filesBytes: number;
  cacheBytes: number;
  accountsBytes: number;
  snapshotsBytes: number;
  resourcesBytes: number;
  clientAssetsBytes: number;
  editsBytes: number;
  pickedApkBytes: number;
  patchedApkBytes: number;
  capturesBytes: number;
  updateCleanupBytes: number;
  otherFilesBytes: number;
  otherCacheBytes: number;
}
export function usageGroups(data: StorageBreakdown) {
  // Files and cache describe location, not additional usage. Each leaf appears once.
  const groups = [
    { label: "files.title", color: "#179989", items: [
      { label: "storage.assets", bytes: data.clientAssetsBytes },
      { label: "storage.resources", bytes: data.resourcesBytes },
      { label: "storage.edits", bytes: data.editsBytes },
    ] },
    { label: "APK", color: "#6084e7", items: [
      { label: "storage.picked", bytes: data.pickedApkBytes },
      { label: "storage.patched", bytes: data.patchedApkBytes },
    ] },
    { label: "storage.farms", color: "#d89a39", items: [
      { label: "storage.accounts", bytes: data.accountsBytes },
      { label: "snapshots.title", bytes: data.snapshotsBytes },
    ] },
    { label: "storage.captures", color: "#b17cdc", items: [{ label: "storage.captures", bytes: data.capturesBytes }] },
    { label: "settings.updates", color: "#db7484", items: [{ label: "storage.updateFiles", bytes: data.updateCleanupBytes }] },
    { label: "settings.other", color: "#8995a8", items: [
      { label: "storage.files", bytes: data.otherFilesBytes },
      { label: "storage.cache", bytes: data.otherCacheBytes },
    ] },
  ] as const;
  return groups.map(group => {
    const bytes = group.items.reduce((sum: number, item) => sum + item.bytes, 0);
    return { ...group, bytes, share: data.totalBytes > 0 ? bytes / data.totalBytes : 0 };
  });
}
export const storageApi = {
  breakdown: () => invoke<StorageBreakdown>("storage_breakdown"),
  cleanup: () => invoke<number>("storage_cleanup"),
  clearCaptures: () => invoke<number>("storage_clear_captures"),
  migrate: (target: Storage) => invoke<FarmState>("storage_migrate", { target }),
  snapshotSettings: () => invoke<SnapshotSettings>("snapshot_settings"),
  setSnapshotSettings: (settings: SnapshotSettings) => invoke<SnapshotSettings>("set_snapshot_settings", { settings }),
  snapshotStatus: () => invoke<SnapshotStatus>("snapshot_status"),
  snapshotLatest: () => invoke<SnapshotInfo | null>("snapshot_latest"),
  snapshotList: () => invoke<SnapshotInfo[]>("snapshot_list"),
  snapshotCreate: () => invoke<SnapshotInfo>("snapshot_create"),
  snapshotDelete: (id: string) => invoke<void>("snapshot_delete", { id }),
  snapshotRestore: (id: string) => invoke<BackupContents>("snapshot_restore", { id }),
};
