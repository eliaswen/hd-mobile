import assert from "node:assert/strict";
import { test } from "node:test";
import { highlightsFor, markViewed } from "./highlights.ts";

test("upgrade badges survive restart, not first installs or repeat views", () => {
  const fresh = highlightsFor("0.7.0", null, undefined);
  assert.deepEqual(fresh.unread, []);
  const upgrade = highlightsFor("0.7.0", null, "0.6.1");
  assert.deepEqual(upgrade.unread, ["farm", "snapshots", "storage", "updates"]);
  const viewed = markViewed(upgrade, "storage");
  assert.deepEqual(highlightsFor("0.7.0", JSON.stringify(viewed), "0.6.1").unread, ["farm", "snapshots", "updates"]);
  assert.deepEqual(markViewed(viewed, "about"), viewed);
  assert.deepEqual(highlightsFor("0.7.0", "broken", "0.7.0").unread, []);
  assert.deepEqual(highlightsFor("0.6.0", JSON.stringify(fresh), "0.6.1").unread, []);
  assert.deepEqual(highlightsFor("0.7.1", JSON.stringify(viewed), undefined).unread, viewed.unread);
});
