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

test("server summaries track the bundled server independently and stay unread until closed", () => {
  const fresh = highlightsFor("0.7.0", null, undefined, "0.5.4");
  assert.deepEqual(fresh.unread, []);
  assert.equal(fresh.serverVersion, "0.5.4");
  assert.deepEqual(highlightsFor("0.7.0", JSON.stringify(fresh), undefined, "0.5.5").unread, ["server-summary"]);
  const upgrade = highlightsFor("0.7.1", JSON.stringify(fresh), undefined, "0.5.10");
  assert.deepEqual(upgrade.unread, ["server-summary"]);
  const restarted = highlightsFor("0.7.1", JSON.stringify(upgrade), undefined, "0.5.10");
  assert.deepEqual(restarted, upgrade);
  const read = markViewed(restarted, "server-summary");
  assert.deepEqual(highlightsFor("0.7.2", JSON.stringify(read), undefined, "0.5.10").unread, []);
  assert.deepEqual(highlightsFor("0.7.2", JSON.stringify(upgrade), undefined, "0.5.9").unread, []);
  assert.deepEqual(highlightsFor("0.7.2", JSON.stringify(read), undefined, "0.5.11").unread, ["server-summary"]);
});

test("older preferences introduce the summary on upgrade without reviving dismissed features", () => {
  const old = highlightsFor("0.7.0", null, "0.6.1");
  const viewed = markViewed(old, "storage");
  const upgraded = highlightsFor("0.7.1", JSON.stringify(viewed), undefined, "0.5.4");
  assert.deepEqual(upgraded.unread, ["server-summary", "farm", "snapshots", "updates"]);
  assert.deepEqual(highlightsFor("0.7.0", JSON.stringify(viewed), undefined, "0.5.4").unread, viewed.unread);
  assert.deepEqual(highlightsFor("0.7.0", JSON.stringify({ version: "0.7.0", serverVersion: "0.5.4", unread: {} }), undefined, "0.5.4").unread, []);
});
