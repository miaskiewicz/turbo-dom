// Chrome 158 control for turbo-dom-layout's `LayoutSnapshot::generated_fragment_origin`
// (miaskiewicz/turbo-dom#670): for every element with a `data-sid`, record which
// CSS generated-content pseudos Chrome emits (`::before`, `::after`, `::marker`) and
// each pseudo's border-box rectangle. The Rust integration test replays the fixture
// through the live snapshot and asserts that every fragment Chrome attributes to a
// pseudo of a mapped source element resolves through `generated_fragment_origin` to
// the SAME source id. The `::before`/`::after` rows document Chrome's behaviour while
// the engine's admission is still bounded to `::marker`; the fixture row's
// `admitted` flag separates "implemented and therefore gated" from "captured for a
// later wave".
//
// Each case is one offline document (viewport 1024x768, device scale factor 1). The
// document supplied to Chrome is `<!doctype html><html><body>${html}</body></html>`
// verbatim; its sha256 is recorded in the fixture so the Rust test can rebuild the
// same bytes without re-trusting the probe source after a review.
//
// Usage: node scripts/generated-fragment-origin-chrome-control.mjs \
//          --chrome /path/to/Google\ Chrome\ for\ Testing \
//          --out    crates/turbo-dom-layout/tests/fixtures/generated_origin_chrome158.json
//
// PLAYWRIGHT_CORE picks a playwright-core install; defaults to the turbo-surf sibling.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = fileURLToPath(new URL("./", import.meta.url));
const repo = resolve(here, "..");
const { values } = parseArgs({
  options: { chrome: { type: "string" }, out: { type: "string" } },
});
const chromePath = values.chrome || process.env.CHROME_EXECUTABLE;
if (!chromePath) {
  throw new Error("pass --chrome /path/to/Chrome 158 (or set CHROME_EXECUTABLE)");
}
const out = resolve(
  values.out ||
    resolve(
      repo,
      "crates/turbo-dom-layout/tests/fixtures/generated_origin_chrome158.json",
    ),
);
const playwrightCore =
  process.env.PLAYWRIGHT_CORE ||
  resolve(repo, "../turbo-surf/node_modules/playwright-core");
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(
  `${playwrightCore}/package.json`,
).version;

const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");

// Cases must stay self-contained plain HTML (no scripts, no external resources).
// `data-sid=<n>` is the stable identity the Rust snapshot's `SourceIdentity.id`
// also carries. Every pseudo used here is `::before`, `::after` or `::marker`;
// all of which are the categories `generated_fragment_origin` must name.
const cases = [
  {
    id: "before-only",
    html:
      `<style>p[data-sid="1"]::before{content:"B "}</style>` +
      `<p data-sid="1">main</p>`,
  },
  {
    id: "after-only",
    html:
      `<style>p[data-sid="1"]::after{content:" A"}</style>` +
      `<p data-sid="1">main</p>`,
  },
  {
    id: "before-and-after",
    html:
      `<style>p[data-sid="1"]::before{content:"B "}p[data-sid="1"]::after{content:" A"}</style>` +
      `<p data-sid="1">main</p>`,
  },
  {
    id: "counter-list-item",
    html:
      `<style>li{counter-increment:list-item}li::before{content:counter(list-item) ". "}</style>` +
      `<ol data-sid="1">` +
      `<li data-sid="2">first</li>` +
      `<li data-sid="3">second</li>` +
      `</ol>`,
  },
  {
    id: "content-attr",
    html:
      `<style>span[data-sid="1"]::before{content:attr(data-x)" | "}</style>` +
      `<span data-sid="1" data-x="label">body</span>`,
  },
  {
    id: "marker-on-li",
    html:
      `<ol data-sid="1">` +
      `<li data-sid="2">alpha</li>` +
      `<li data-sid="3">beta</li>` +
      `</ol>`,
  },
  {
    id: "before-inside-flex-item",
    html:
      `<style>.flex{display:flex}.flex>div[data-sid="2"]::before{content:"F "}</style>` +
      `<div class="flex" data-sid="1">` +
      `<div data-sid="2">kid</div>` +
      `<div data-sid="3">sib</div>` +
      `</div>`,
  },
  {
    id: "after-inside-grid-item",
    html:
      `<style>.grid{display:grid;grid-template-columns:1fr 1fr}.grid>div[data-sid="2"]::after{content:" G"}</style>` +
      `<div class="grid" data-sid="1">` +
      `<div data-sid="2">left</div>` +
      `<div data-sid="3">right</div>` +
      `</div>`,
  },
  {
    id: "marker-plus-before-on-li",
    html:
      `<style>li[data-sid="2"]::before{content:"B "}</style>` +
      `<ol data-sid="1">` +
      `<li data-sid="2">first</li>` +
      `<li data-sid="3">second</li>` +
      `</ol>`,
  },
  {
    id: "nested-before-in-body",
    html:
      `<style>` +
      `div[data-sid="1"]::before{content:"outer"}` +
      `div[data-sid="2"]::before{content:"inner"}` +
      `</style>` +
      `<div data-sid="1">` +
      `<div data-sid="2">kid</div>` +
      `</div>`,
  },
  {
    id: "none-no-pseudos",
    html: `<p data-sid="1">plain</p>`,
  },
];

const casesPayload = JSON.stringify(cases);
const browser = await chromium.launch({
  executablePath: chromePath,
  headless: true,
  args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
  const version = browser.version();
  if (!version.startsWith("158.")) {
    throw new Error(`Expected Chromium 158.x, got ${version}`);
  }
  const context = await browser.newContext({
    viewport: { width: 1024, height: 768 },
    deviceScaleFactor: 1,
  });
  await context.setOffline(true);
  const page = await context.newPage();
  const cdp = await context.newCDPSession(page);
  const rows = [];
  for (const input of cases) {
    const document = `<!doctype html><html><body>${input.html}</body></html>`;
    await page.setContent(document);
    // Walk the CDP DOM tree: every element with `data-sid` yields each of its
    // `::before` / `::after` / `::marker` pseudo elements, if any, together with
    // the pseudo's border-box quad from `DOM.getBoxModel`.
    const { root } = await cdp.send("DOM.getDocument", {
      depth: -1,
      pierce: true,
    });
    const pseudos = [];
    async function walk(node) {
      const attrs = node.attributes || [];
      let sid = null;
      for (let i = 0; i < attrs.length; i += 2) {
        if (attrs[i] === "data-sid") sid = Number(attrs[i + 1]);
      }
      if (sid !== null) {
        for (const pseudo of node.pseudoElements || []) {
          const kind = pseudo.pseudoType;
          if (kind !== "before" && kind !== "after" && kind !== "marker") {
            continue;
          }
          let rect = null;
          try {
            const { model } = await cdp.send("DOM.getBoxModel", {
              nodeId: pseudo.nodeId,
            });
            const q = model.border;
            rect = [q[0], q[1], q[2] - q[0], q[5] - q[1]];
          } catch {
            rect = null;
          }
          pseudos.push({ sid, kind, rect });
        }
      }
      for (const child of node.children || []) await walk(child);
    }
    await walk(root);
    const observed = await page.evaluate(() => {
      // Every element with a data-sid plus the full computed content string of
      // each of its ::before/::after/::marker pseudos. A pseudo whose generated
      // tree is empty returns the literal "none".
      const out = [];
      for (const el of document.querySelectorAll("[data-sid]")) {
        const sid = Number(el.getAttribute("data-sid"));
        for (const kind of ["before", "after", "marker"]) {
          const style = getComputedStyle(el, `::${kind}`);
          const content = style.content;
          if (!content || content === "none") continue;
          out.push({ sid, kind, content });
        }
      }
      return out;
    });
    rows.push({ id: input.id, pseudos, observed });
  }
  const fixture = {
    generator: "scripts/generated-fragment-origin-chrome-control.mjs",
    browser: version,
    playwrightCore: playwrightVersion,
    viewport: [1024, 768],
    offline: true,
    casesSha256: hash(casesPayload),
    collectorSha256: hash(readFileSync(fileURLToPath(import.meta.url))),
    cases: cases.map(({ id, html }) => ({ id, html })),
    rows,
  };
  writeFileSync(out, `${JSON.stringify(fixture, null, 2)}\n`);
  console.log(JSON.stringify({ version, cases: rows.length, out }));
} finally {
  await browser.close();
}
