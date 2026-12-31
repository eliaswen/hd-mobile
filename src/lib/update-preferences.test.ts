import assert from "node:assert/strict";
import { test } from "node:test";
import { shouldShowUpdate, shouldAutoDownload } from "./update-preferences.ts";

test("automatic downloads require opt-in, checking, Android, an APK and a non-skipped release", () => {
  const allowed = { enabled: true, checking: true, android: true, version: "2", skipped: null, hasApk: true };
  assert.equal(shouldAutoDownload(allowed), true);
  for (const change of [{ enabled: false }, { checking: false }, { android: false }, { version: null }, { skipped: "2" }, { hasApk: false }]) {
    assert.equal(shouldAutoDownload({ ...allowed, ...change }), false);
  }
});

test("new releases show unless skipped, while a session dismissal hides the prompt", () => {
  assert.equal(shouldShowUpdate("0.7.0", null, false), true);
  assert.equal(shouldShowUpdate("0.7.0", "0.6.9", false), true);
  assert.equal(shouldShowUpdate("0.7.0", "0.7.0", false), false);
  assert.equal(shouldShowUpdate("0.7.0", null, true), false);
});

test("forced Settings offers ignore both skipped versions and session dismissal", () => {
  assert.equal(shouldShowUpdate("0.7.0", "0.7.0", false, true), true);
  assert.equal(shouldShowUpdate("0.7.0", "0.7.0", true, true), true);
  assert.equal(shouldShowUpdate("0.7.0", null, true, true), true);
});

test("manual checks do not reopen the app-wide offer after reminder-later", () => {
  assert.equal(shouldShowUpdate("0.8.0", null, true), false);
});
