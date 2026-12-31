/** Eligibility is evaluated only after an automatic startup check. */
export function shouldAutoDownload(options: {
  enabled: boolean; checking: boolean; android: boolean;
  version: string | null; skipped: string | null; hasApk: boolean;
}): boolean {
  return options.enabled && options.checking && options.android && options.hasApk &&
    options.version !== null && options.version !== options.skipped;
}

/** Whether the global update offer should be visible in this app session. */
export function shouldShowUpdate(
  version: string,
  skippedVersion: string | null,
  dismissedThisSession: boolean,
  force = false,
): boolean {
  return force || (!dismissedThisSession && skippedVersion !== version);
}
