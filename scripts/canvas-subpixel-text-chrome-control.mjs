// Chrome 158 pixel oracle for turbo-dom-raster's canvas fillText at NON-INTEGER
// `(x, y)` origins (miaskiewicz/turbo-dom#672). Chrome 158 rasters canvas text
// through Skia with horizontal subpixel pens (quarter-pixel phases) and a
// whole-pixel baseline snap; the raster's subpixel admission must byte-match
// that readback.
//
// The 12 cases cover the three fractional origins (`(10.25, 20.5)`,
// `(10.5, 20.5)`, `(10.75, 20.0)`) × two font sizes (16px / 24px) × two
// weights (regular / bold) of the same kerned pair ("AV"), so a byte-exact
// admission has to carry the fractional X through the glyph pen without
// rounding and still snap the baseline to a whole pixel.
//
// Font: Liberation Serif Regular + Bold (crates/turbo-dom-layout/assets/fonts)
// loaded through `@font-face` so the host does not substitute. The raster
// resolves the same bundled family by name, so the control is host-independent.
//
// Usage: CHROME_EXECUTABLE=... node scripts/canvas-subpixel-text-chrome-control.mjs
//   PLAYWRIGHT_CORE defaults to the oracle-deps copy under .evidence/.
// Writes crates/turbo-dom-raster/tests/fixtures/canvas_subpixel_text_chrome158.json.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..");
const require = createRequire(import.meta.url);
const executablePath = process.env.CHROME_EXECUTABLE;
if (!executablePath) {
  throw new Error("Set CHROME_EXECUTABLE to the reviewed Chrome 158 binary");
}
const playwrightCore =
  process.env.PLAYWRIGHT_CORE ||
  resolve(repo, ".evidence/whole-pr-coverage-2026-12-09/oracle-deps/node_modules/playwright-core");
const { chromium } = require(playwrightCore);

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const fontsDir = join(repo, "crates/turbo-dom-layout/assets/fonts");
const FACES = [
  ["Liberation Serif", "liberation-serif/LiberationSerif-Regular.ttf", 400],
  ["Liberation Serif", "liberation-serif/LiberationSerif-Bold.ttf", 700],
];
const css = FACES.map(([family, file, weight]) => {
  const type = file.endsWith(".otf") ? "font/otf" : "font/ttf";
  const b64 = readFileSync(join(fontsDir, file)).toString("base64");
  return `@font-face{font-family:"${family}";src:url(data:${type};base64,${b64});font-weight:${weight}}`;
}).join("");
const fontFiles = Object.fromEntries(
  FACES.map(([, file]) => [file, sha256(readFileSync(join(fontsDir, file)))]),
);

const ORIGINS = [
  [10.25, 20.5],
  [10.5, 20.5],
  [10.75, 20.0],
];
const SIZES = [16, 24];
const WEIGHTS = [
  ["regular", 400],
  ["bold", 700],
];
const TEXT = "AV";
const CANVAS = [80, 36];

const CASES = [];
for (const [x, y] of ORIGINS) {
  for (const size of SIZES) {
    for (const [weightName, weight] of WEIGHTS) {
      const font = `${weight === 700 ? "bold " : ""}${size}px "Liberation Serif"`;
      CASES.push({
        id: `${weightName}-${size}px-x${x}-y${y}`,
        font,
        text: TEXT,
        origin: [x, y],
      });
    }
  }
}

const server = createServer((_, res) => {
  res.writeHead(200, { "content-type": "text/html" });
  res.end(`<!doctype html><html><head><style>${css}</style></head><body></body></html>`);
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
let browser;
try {
  browser = await chromium.launch({ executablePath, headless: true });
  if (!browser.version().startsWith("158.")) {
    throw new Error(`Expected Chrome 158, got ${browser.version()}`);
  }
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  const result = await page.evaluate(
    async ({ cases, canvas }) => {
      const [w, h] = canvas;
      // Preload every face so the first paint does not fall back.
      for (const { font } of cases) await document.fonts.load(font);
      return cases.map(({ id, font, text, origin }) => {
        const c = document.createElement("canvas");
        c.width = w;
        c.height = h;
        const ctx = c.getContext("2d");
        ctx.font = font;
        ctx.fillStyle = "#000";
        ctx.fillText(text, origin[0], origin[1]);
        const { data } = ctx.getImageData(0, 0, w, h);
        return {
          id,
          font: ctx.font,
          text,
          origin,
          measureWidth: ctx.measureText(text).width,
          rgba: Array.from(data),
        };
      });
    },
    { cases: CASES, canvas: CANVAS },
  );
  const control = {
    browser: `Chrome/${browser.version()}`,
    collectorSha256: sha256(readFileSync(fileURLToPath(import.meta.url))),
    fontFiles,
    canvas: CANVAS,
    cases: result,
  };
  const out = join(
    repo,
    "crates/turbo-dom-raster/tests/fixtures/canvas_subpixel_text_chrome158.json",
  );
  writeFileSync(out, `${JSON.stringify(control)}\n`);
  console.log(`${out}: ${control.browser} (${result.length} cases)`);
} finally {
  if (browser) await browser.close();
  server.close();
}
