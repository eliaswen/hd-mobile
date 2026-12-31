import { test } from "node:test";
import assert from "node:assert/strict";
import { usageGroups, type StorageBreakdown } from "./storage.ts";

const sample: StorageBreakdown = {
  filesBytes: 36, cacheBytes: 30, totalBytes: 66,
  accountsBytes: 1, snapshotsBytes: 2, resourcesBytes: 3, clientAssetsBytes: 4,
  editsBytes: 5, pickedApkBytes: 6, capturesBytes: 7, otherFilesBytes: 8,
  patchedApkBytes: 9, updateCleanupBytes: 10, otherCacheBytes: 11,
};

test("storage includes every category once without adding overlapping subtotals", () => {
  const groups = usageGroups(sample);
  assert.equal(groups.reduce((sum, group) => sum + group.bytes, 0), sample.totalBytes);
  assert.deepEqual(groups.flatMap(g => g.items.map(i => i.bytes)).sort((a,b) => a-b), [1,2,3,4,5,6,7,8,9,10,11]);
  const empty = Object.fromEntries(Object.keys(sample).map(key => [key, 0])) as unknown as StorageBreakdown;
  assert.ok(usageGroups(empty).every(g => g.share === 0));
});
