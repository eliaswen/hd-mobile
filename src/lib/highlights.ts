// Bump the edition when shipping a new set of highlights, not for patch releases.
const edition = 1;
const features = ["farm", "snapshots", "storage", "updates"];
export const highlightsKey = "hd-mobile.feature-highlights";
export type Highlights = { version: string; edition: number; unread: string[]; serverVersion?: string };

// Setup records predate the highlights preference, so existing installs can
// still see the first tour without showing it on a clean installation.
export function highlightsFor(version: string, saved: string | null, previous?: string, serverVersion?: string): Highlights {
  let state: Partial<Highlights> | null = null;
  try { state = JSON.parse(saved ?? "null"); } catch { /* use setup history */ }
  const from = typeof state?.version === "string" ? state.version : previous;
  const upgraded = from && version.localeCompare(from, "en", { numeric: true }) > 0;
  const unread = state?.edition === edition && Array.isArray(state.unread)
    ? features.filter((id) => state.unread?.includes(id))
    : upgraded ? [...features] : [];
  if (serverVersion) {
    const previousServer = typeof state?.serverVersion === "string" ? state.serverVersion : undefined;
    // Older preferences have no server version. Show the current summary on
    // their next mobile upgrade; clean installations do not get a tour.
    const serverUpgraded = previousServer
      ? serverVersion.localeCompare(previousServer, "en", { numeric: true }) > 0
      : upgraded;
    if (serverUpgraded || (serverVersion === previousServer && Array.isArray(state?.unread) && state.unread.includes("server-summary"))) {
      unread.unshift("server-summary");
    }
  }
  return { version, edition, unread, ...(serverVersion ? { serverVersion } : {}) };
}

export function markViewed(state: Highlights, view: string): Highlights {
  return { ...state, unread: state.unread.filter((id) => id !== view) };
}
