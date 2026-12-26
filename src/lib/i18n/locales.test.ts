// Checks every translation against the English text. Run with `npm test`.
import assert from "node:assert/strict";
import { readdirSync } from "node:fs";
import { test } from "node:test";
import en, { type MessageKey } from "./en.ts";

const only = process.env.LOCALES?.split(",");
const files = readdirSync(import.meta.dirname).filter((f) => /^[a-z]{2}(-[A-Za-z]+)?\.ts$/.test(f) && f !== "en.ts");

/** The values and markup a translation must keep. */
function shape(text: string) {
  return {
    values: [...text.matchAll(/\{\w+\}/g)].map((m) => m[0]).sort(),
    bold: [...text.matchAll(/\*\*[^*]+\*\*/g)].length,
    stars: text.split("*").length - 1,
    links: [...text.matchAll(/\[[^[\]]+\]/g)].length,
  };
}

/** Instructions that name something to tap, and the keys that thing is drawn with. */
const quotes: Partial<Record<MessageKey, MessageKey[]>> = {
  "setup.permission.text": ["mock.unknownApps", "mock.allowSource"],
  "setup.permission.legacy": ["mock.security", "mock.unknownSources", "mock.ok"],
  "setup.pick.closeAd": ["mock.close"],
  "setup.pick.samsung": ["mock.download"],
  "setup.pick.firefox": ["mock.download"],
  "setup.pick.otherBrowser": ["mock.download"],
  "setup.pick.chromium": ["mock.download"],
  "installModal.text": ["mock.install"],
  "installModal.xiaomi": ["mock.install"],
  "installModal.playProtectText": ["mock.moreDetails", "mock.installAnyway", "mock.ok"],
  "files.warning": ["settings.kick"],
  "settings.launchGame": ["home.playButton"],
};

for (const file of files) {
  const locale = file.slice(0, -3);
  if (only && !only.includes(locale)) continue;
  test(locale, async () => {
    const { default: messages } = (await import(`./${file}`)) as { default: Record<string, string> };
    assert.deepEqual(Object.keys(messages), Object.keys(en), "the keys, in the order of en.ts");
    for (const [key, text] of Object.entries(messages)) {
      assert.ok(text.trim() !== "", `${key} is empty`);
      assert.deepEqual(shape(text), shape(en[key as MessageKey]), key);
    }
    const wrong = Object.entries(quotes).flatMap(([key, labels]) =>
      labels.filter((label) => !messages[key].includes(messages[label])).map((label) => `${key} lacks "${messages[label]}"`),
    );
    assert.deepEqual(wrong, [], "instructions name the labels on screen");
  });
}
