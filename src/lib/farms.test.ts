import assert from "node:assert/strict";
import { test } from "node:test";
import { farmManagementAllowed } from "./farms.ts";
import { readFileSync } from "node:fs";

test("farm management is available only while the server is stopped", () => {
  assert.equal(farmManagementAllowed("stopped"), true);
  for (const state of ["starting", "running", "stopping", "failed"] as const) {
    assert.equal(farmManagementAllowed(state), false, state);
  }
});

test("farm picker keeps selection direct and secondary actions in a disclosure", () => {
  const panel = readFileSync(new URL("./components/FarmPanel.svelte", import.meta.url), "utf8");
  assert.match(panel, /<details class="farm-menu"/);
  assert.match(panel, /<summary[^>]*aria-label=/);
  assert.match(panel, /farms\.select\(farm\.id\)/);
  const menu = panel.match(/<details class="farm-menu"[\s\S]*?<\/details>/)?.[0] ?? "";
  for (const action of ["duplicate", "rename", "archive"]) assert.ok(menu.includes(`"${action}"`) || menu.includes(`${action}(`), action);
  assert.match(panel, /\{#if compact\}/);
  assert.match(panel, /class="farm-art"/);
});
