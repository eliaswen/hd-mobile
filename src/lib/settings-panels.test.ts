import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { storageApi } from './storage.ts';

const source = readFileSync(new URL('../routes/Settings.svelte', import.meta.url), 'utf8');
test('settings mounts updates only when selected and does not change global dismissal', () => {
  assert.match(source, /\{#if panel === "updates"\}[\s\S]*?<UpdatePrompt force\s*\/>[\s\S]*?\{\/if\}/);
  assert.doesNotMatch(source, /showUpdateInSettings/);
});
test('settings uses migration rather than a mutable storage selector', () => {
  assert.doesNotMatch(source, /bind:value=\{form\.storage\}/);
  assert.match(source, /<StoragePanel/);
});
test('all settings sections are conditionally mounted while form state stays in the parent', () => {
  for (const panel of ['server', 'files', 'updates', 'backup', 'about']) {
    assert.ok(source.includes(`{#if panel === "${panel}"}\n<section`), panel);
  }
  assert.match(source, /let form = \$state<ServerSettings \| null>/);
  assert.match(source, /let passphrase = \$state/);
  assert.doesNotMatch(source, /hidden=\{panel/);
});
test('game files stay gated and telemetry belongs to Other', () => {
  assert.doesNotMatch(source, /onassets|panel === "privacy"/);
  assert.match(source, /panel === "files"[\s\S]*?files.wip/);
  assert.match(source, /panel === "about"[\s\S]*?telemetry.title/);
  assert.match(source, /<AutomaticBackup/);
  assert.match(source, /<AutoDownload/);
});
test('storage wrappers send the specified Tauri command and arguments', async () => {
  const calls: unknown[] = [];
  Object.assign(globalThis, { window: { __TAURI_INTERNALS__: { invoke: async (command: string, args: unknown) => { calls.push([command, args]); return null; } } } });
  await storageApi.migrate('sqlite');
  await storageApi.snapshotRestore('abc');
  await storageApi.setSnapshotSettings({ enabled: false, retention: 2, maxBytes: 100 });
  assert.deepEqual(calls, [
    ['storage_migrate', { target: 'sqlite' }],
    ['snapshot_restore', { id: 'abc' }],
    ['set_snapshot_settings', { settings: { enabled: false, retention: 2, maxBytes: 100 } }],
  ]);
});
