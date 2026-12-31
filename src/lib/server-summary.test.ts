import assert from "node:assert/strict";
import { test } from "node:test";
import { serverSummary } from "./server-summary.ts";

test("copies the summary with caveats and attribution, excluding benchmark and progress reports", () => {
  assert.equal(serverSummary(
    "## Summary\r\n\r\n- Towns work, but are untested.\r\n\r\n"
    + "### Limitations\r\nPersonal trains are missing.\r\n\r\n"
    + "_Summary written by AI._\r\n\r\n## Turn replay benchmark\r\nReport\r\n## Progress\r\n57%",
  ), "- Towns work, but are untested.\n\n### Limitations\nPersonal trains are missing.\n\n_Summary written by AI._");
});

test("recognizes alternate summary headings and ignores headings inside code blocks", () => {
  for (const heading of ["Summary:", "## Summary", "# SUMMARY: #"]) {
    assert.equal(serverSummary(`${heading}\n\n- Fix.\n~~~text\n## Example\n~~~\n# Commits\n...`),
      "- Fix.\n~~~text\n## Example\n~~~");
  }
  assert.equal(serverSummary("## Summary\n- Fix."), "- Fix.");
  assert.equal(serverSummary("## Commits\n- Fix."), "");
  assert.equal(serverSummary("## Summary\n\n## Progress\n..."), "");
  assert.equal(serverSummary(""), "");
});
