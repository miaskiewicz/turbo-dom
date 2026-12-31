import test from "node:test";
import { strict as assert } from "node:assert";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "..", "..");
const slug = "dom-nodes-mutationobserver-xml-parser";
const url = "/dom/nodes/MutationObserver-xml-parser.xhtml";
const wptSource = "dom/nodes/MutationObserver-xml-parser.xhtml";
const expectedSha256 = "9fcf1e5e2bac3e51ad8d773cf6618a80d0df6bbc2395f6c6c7b861145fea6166";
const expectedGitBlob = "012b2d8ef8337c02fca0c3e42da36bf5bf327434";
const expectedLanes = ["native/spec", "native/chrome-158", "wasm/spec", "wasm/chrome-158"];

function gitBlobSha1(bytes) {
  const header = Buffer.from(`blob ${bytes.length}\0`);
  return createHash("sha1").update(Buffer.concat([header, bytes])).digest("hex");
}

test(`batch-07 ${url}: selection/baseline/chrome triplet + vendored source + Chrome pin`, () => {
  const sel = JSON.parse(readFileSync(join(here, `${slug}.selection.json`), "utf8"));
  const base = JSON.parse(readFileSync(join(here, `${slug}.baseline.json`), "utf8"));
  const chrome = JSON.parse(readFileSync(join(here, `${slug}.chrome.json`), "utf8"));

  assert.equal(sel.url, url, "selection.url mismatch");
  assert.equal(sel.source, wptSource, "selection.source mismatch");
  assert.equal(sel.sourceSha256, expectedSha256, "selection.sourceSha256 mismatch");
  assert.equal(sel.sourceGitBlob, expectedGitBlob, "selection.sourceGitBlob mismatch");
  assert.deepEqual([...sel.npmFourLanes].sort(), [...expectedLanes].sort());

  assert.equal(base.url, url, "baseline.url mismatch");
  for (const lane of expectedLanes) {
    assert.ok(base.npmLanes[lane], `baseline missing lane ${lane}`);
  }
  assert.ok(base.rustBrowserEnvLane, "baseline missing rustBrowserEnvLane");

  assert.equal(chrome.url, url, "chrome.url mismatch");
  const pin = JSON.parse(readFileSync(join(repo, "scripts/agent/chrome-oracle-pin.json"), "utf8"));
  assert.equal(chrome.chrome158.version, pin.version, "chrome pin version drift");
  assert.equal(chrome.chrome158.executableSha256, pin.executable_sha256, "chrome pin SHA drift");

  const vendored = readFileSync(join(here, "wpt-resources", wptSource));
  const blob = gitBlobSha1(vendored);
  const sha256 = createHash("sha256").update(vendored).digest("hex");
  assert.equal(blob, expectedGitBlob, "vendored WPT source git-blob drift");
  assert.equal(sha256, expectedSha256, "vendored WPT source SHA-256 drift");

  if (chrome.captureStatus === "CAPTURED") {
    assert.ok(chrome.rows && Array.isArray(chrome.rows), "captured chrome.rows missing");
    assert.ok(chrome.rows.length > 0, "captured chrome.rows empty");
  }
});
