// Draft only. Parent runs each addon in a fresh externally bounded Node process.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const [rootArg, addonArg, outArg, mode] = process.argv.slice(2);
assert.ok(rootArg && addonArg && outArg && ["baseline", "candidate"].includes(mode));
const root = resolve(rootArg), addon = resolve(addonArg), out = resolve(outArg);
assert.ok(isAbsolute(addon) && addon.endsWith(".node"));
mkdirSync(out, { recursive: false });
const hash = (value) => createHash("sha256").update(value).digest("hex");
const addonSha = hash(readFileSync(addon));
process.env.TURBO_SURF_NAPI_PATH = addon;
const here = dirname(fileURLToPath(import.meta.url));
const inputBytes = readFileSync(join(here, "fixed-static-origin-inputs-v2.json"));
const input = JSON.parse(inputBytes);
const oracle = JSON.parse(readFileSync(join(here, "fixed-static-origin-chrome158-v3.json")));
assert.equal(oracle.chromeVersion, "158.0.8127.88");
assert.equal(oracle.sourceSha256, hash(inputBytes));
assert.deepEqual(input.viewport, [400, 220]);
const native = createRequire(import.meta.url)(join(root, "rust/crates/turbo-surf-napi/index.js"));
for (const name of ["liveOpen", "liveReadSnapshot", "liveClose", "screenshotWithAssets", "screenshotCapture"])
  assert.equal(typeof native[name], "function", `Missing actual export ${name}`);
const { pngPixels } = await import(pathToFileURL(join(root, "harness/hotpath/png-pixels.mjs")));
const { newPage } = await import(pathToFileURL(join(root, "rust/playwright-shim/index.mjs")));
assert.equal(typeof newPage, "function");
const rows = [], errors = [];
const [width, height] = input.viewport;

function exactColorMask(image, bounds, color) {
  const [x0, y0, x1, y1, count] = bounds;
  assert.equal(count, count === 0 ? 0 : (x1 - x0 + 1) * (y1 - y0 + 1));
  let mismatches = 0, actualCount = 0;
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    const pixel = image.pixel(x, y);
    const actual = pixel[0] === color[0] && pixel[1] === color[1] && pixel[2] === color[2]
      && (pixel.length === 3 || pixel[3] === 255);
    const expected = count > 0 && x >= x0 && x <= x1 && y >= y0 && y <= y1;
    actualCount += Number(actual);
    mismatches += Number(actual !== expected);
  }
  return { expectedCount: count, actualCount, mismatches };
}

function record(id, form, api, bytes, expected) {
  const image = pngPixels(bytes);
  assert.deepEqual([image.width, image.height], [width, height]);
  const red = exactColorMask(image, expected.red, [255, 0, 0]);
  const blue = exactColorMask(image, expected.blue, [0, 0, 255]);
  let wholeControlMismatches = 0;
  if (id === "no-transform") {
    for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
      const contains = ([a, b, c, d, n]) => n > 0 && x >= a && y >= b && x <= c && y <= d;
      const wanted = contains(expected.red) ? [255, 0, 0] : contains(expected.blue) ? [0, 0, 255] : [255, 255, 255];
      const p = image.pixel(x, y);
      if (p[0] !== wanted[0] || p[1] !== wanted[1] || p[2] !== wanted[2] || (p.length === 4 && p[3] !== 255)) wholeControlMismatches++;
    }
  }
  const name = `${id}-${form}-${api}.png`;
  writeFileSync(join(out, name), bytes);
  rows.push({ id, form, api, png: name, pngSha256: hash(bytes), red, blue, wholeControlMismatches,
    pass: red.mismatches === 0 && blue.mismatches === 0 && wholeControlMismatches === 0 });
}

for (const id of ["exact-issue693", "no-transform"]) {
  const source = input.cases.find((item) => item.id === id);
  const expected = oracle.cases.find((item) => item.id === id);
  assert.ok(source && expected);
  let session;
  try {
    session = await native.liveOpen(source.html, "https://consumer-693.invalid/", undefined, undefined, undefined,
      JSON.stringify({ viewport: [width, height] }));
    const snapshot = JSON.parse(native.liveReadSnapshot(session,
      "const b=document.querySelector('#child').getBoundingClientRect(); return [b.x,b.y,b.width,b.height];"));
    assert.equal(typeof snapshot.html, "string");
    writeFileSync(join(out, `${id}-live-snapshot.json`), JSON.stringify(snapshot, null, 2));
    const forms = { original: source.html, "chrome-serialized": expected.html, "surf-serialized": snapshot.html };
    for (const [form, html] of Object.entries(forms)) {
      writeFileSync(join(out, `${id}-${form}.html`), html);
      for (const api of ["screenshotWithAssets", "screenshotCapture"]) {
        const bytes = api === "screenshotWithAssets"
          ? native.screenshotWithAssets(html, "", {}, width, height, false, false)
          : native.screenshotCapture(html, "", {}, width, height, JSON.stringify({ fullPage: false, systemFonts: false }), "{}");
        record(id, form, api, bytes, expected);
      }
      const page = newPage({ viewport: { width, height } });
      try {
        await page.setContent(html);
        record(id, form, "shim", await page.screenshot({ externalCss: false, fullPage: false, systemFonts: false }), expected);
      } finally { await page.close(); }
    }
  } catch (error) {
    errors.push({ id, error: String(error.stack ?? error) });
  } finally { if (session !== undefined) native.liveClose(session); }
}
assert.equal(hash(readFileSync(addon)), addonSha);
const negativeControlPass = rows.filter((r) => r.id === "no-transform").length === 9
  && rows.filter((r) => r.id === "no-transform").every((r) => r.pass);
const complete = rows.length === 18 && errors.length === 0;
const regression = rows.filter((r) => r.id === "exact-issue693" && !r.pass);
const pass = complete && negativeControlPass
  && (mode === "candidate" ? rows.every((r) => r.pass) : regression.length > 0);
const report = { mode, pass, complete, root, addon, addonSha256: addonSha, rows, errors, negativeControlPass,
  actualPixelScope: "Every red/blue pixel compared to independent Chrome158 masks. No-transform control checks full RGBA. Issue text/font pixels are saved but not claimed full-image-equal.",
  oracle: { chromeVersion: oracle.chromeVersion, sourceSha256: oracle.sourceSha256, collectorSha256: oracle.collectorSha256 },
  baselinePolicy: "Baseline must exhibit an actual issue693 color-mask failure, preserve all raw outputs and pass the independent no-transform control. Per-API/per-form failures remain explicit.",
  limits: "Parent must impose an OS process deadline. No network resources in fixtures. No browser/native full-fingerprint or timing claim." };
writeFileSync(join(out, "REPORT.json"), JSON.stringify(report, null, 2));
console.log(JSON.stringify({ mode, pass, complete, captures: rows.length, issueFailures: regression.length }));
process.exitCode = pass ? 0 : 1;
