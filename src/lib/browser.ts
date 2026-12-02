// Which browser opens the APKMirror link, so the download illustration
// shows that browser's own prompts.
import type { DeviceInfo } from "./api";

/**
 * - chrome: Chrome and the Chromium browsers that keep its download prompts.
 * - brave: Chromium prompts, but its ad blocker removes the pop-up ad.
 * - samsung: Samsung Internet.
 * - firefox: Firefox and its builds (Beta, Nightly, Focus).
 * - other: an unknown browser, or no default (Android asks which app).
 */
export type BrowserFlow = "chrome" | "brave" | "samsung" | "firefox" | "other";

export interface Browser {
  flow: BrowserFlow;
  /** How to call it in the instructions. */
  name: string;
}

const known: [RegExp, BrowserFlow, string][] = [
  [/^com\.(android\.chrome|chrome\.(beta|dev|canary))$/, "chrome", "Chrome"],
  [/^com\.microsoft\.emmx/, "chrome", "Edge"],
  [/^com\.vivaldi\.browser/, "chrome", "Vivaldi"],
  [/^com\.kiwibrowser\.browser/, "chrome", "Kiwi"],
  [/^com\.opera\.(browser|mini\.native)/, "chrome", "Opera"],
  [/^com\.brave\.browser/, "brave", "Brave"],
  [/^com\.sec\.android\.app\.sbrowser/, "samsung", "Samsung Internet"],
  [/^org\.mozilla\.(firefox|firefox_beta|fenix|focus|klar)/, "firefox", "Firefox"],
];

export function detectBrowser(device: DeviceInfo | null | undefined): Browser {
  const pkg = device?.defaultBrowser;
  const match = pkg ? known.find(([re]) => re.test(pkg)) : undefined;
  return match ? { flow: match[1], name: match[2] } : { flow: "other", name: "your browser" };
}
