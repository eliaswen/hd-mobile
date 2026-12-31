/** Extract only the upstream summary, keeping caveats and AI attribution. */
export function serverSummary(body: string): string {
  const lines = body.replace(/\r\n/g, "\n").split("\n");
  let start = -1;
  let level = 2;
  let fence: string | null = null;
  for (let i = 0; i < lines.length; i++) {
    const marker = lines[i].trimStart().match(/^(`{3,}|~{3,})/);
    if (marker) {
      if (!fence) fence = marker[1];
      else if (marker[1][0] === fence[0] && marker[1].length >= fence.length) fence = null;
      continue;
    }
    if (fence) continue;
    const heading = lines[i].match(/^(#{1,6})\s+(.+?)\s*#*\s*$/);
    if (start < 0) {
      if (heading && /^summary:?$/i.test(heading[2])) {
        start = i + 1;
        level = heading[1].length;
      } else if (/^summary:\s*$/i.test(lines[i])) start = i + 1;
    } else if (heading && heading[1].length <= level) {
      return lines.slice(start, i).join("\n").trim();
    }
  }
  return start < 0 ? "" : lines.slice(start).join("\n").trim();
}
