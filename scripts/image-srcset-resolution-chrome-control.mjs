// Chrome 158 parity probe for the HTML "select an image source" algorithm
// (HTML §4.8.4.3) scoped to <img srcset sizes>: given a srcset string, an
// optional sizes string, a viewport width, and a device pixel ratio, record
// the URL Chrome 158 reports via `img.currentSrc`. Backs
// `crates/turbo-dom-browser-env/src/image_srcset.rs`'s pure-Rust
// `resolve_srcset` (miaskiewicz/turbo-dom#673).
//
// The probe serves nothing: every candidate URL is an absolute
// `https://example.invalid/<path>.png` so Chrome's own "parse a srcset
// attribute" + "select an image source" both run with a trivial base URL
// resolution step and `currentSrc` is exactly the chosen candidate URL (an
// unchosen / unresolvable case reports an empty string, recorded as `null`).
//
// Usage:
//   node scripts/image-srcset-resolution-chrome-control.mjs --chrome PATH --out PATH
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw new Error("Pass --chrome and --out");

const hash = (data) => createHash("sha256").update(data).digest("hex");
const executable = hash(readFileSync(values.chrome));
if (
	executable !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw new Error("Chrome pin mismatch");

const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);

// 12 cases exercising the HTML srcset / sizes selection rules:
//   - x descriptors at dpr = 1, 2, 3 (densest fallback), and fractional densities.
//   - w descriptors with no sizes (defaults to 100vw).
//   - w descriptors with a px sizes.
//   - w descriptors with a vw sizes.
//   - w descriptors with a calc() sizes.
//   - w descriptors with a media-conditioned sizes.
//   - empty srcset (no fallback src): no selected source.
//   - trailing / interior commas and whitespace in srcset.
const cases = [
	{
		id: "dpr1_only_x",
		srcset:
			"https://example.invalid/a.png 1x, https://example.invalid/b.png 2x",
		sizes: null,
		viewportWidth: 1024,
		viewportHeight: 768,
		dpr: 1,
	},
	{
		id: "dpr2_only_x",
		srcset:
			"https://example.invalid/a.png 1x, https://example.invalid/b.png 2x",
		sizes: null,
		viewportWidth: 1024,
		viewportHeight: 768,
		dpr: 2,
	},
	{
		id: "dpr3_densest_x",
		srcset:
			"https://example.invalid/a.png 1x, https://example.invalid/b.png 2x",
		sizes: null,
		viewportWidth: 1024,
		viewportHeight: 768,
		dpr: 3,
	},
	{
		id: "fractional_x_ge_dpr",
		srcset:
			"https://example.invalid/a.png 1.5x, https://example.invalid/b.png 2.5x",
		sizes: null,
		viewportWidth: 1024,
		viewportHeight: 768,
		dpr: 2,
	},
	{
		id: "w_no_sizes_dpr1_narrow",
		srcset:
			"https://example.invalid/a.png 400w, https://example.invalid/b.png 800w, https://example.invalid/c.png 1600w",
		sizes: null,
		viewportWidth: 500,
		viewportHeight: 768,
		dpr: 1,
	},
	{
		id: "w_no_sizes_dpr2_narrow",
		srcset:
			"https://example.invalid/a.png 400w, https://example.invalid/b.png 800w, https://example.invalid/c.png 1600w",
		sizes: null,
		viewportWidth: 500,
		viewportHeight: 768,
		dpr: 2,
	},
	{
		id: "w_px_sizes_dpr1",
		srcset:
			"https://example.invalid/a.png 400w, https://example.invalid/b.png 800w, https://example.invalid/c.png 1600w",
		sizes: "200px",
		viewportWidth: 1024,
		viewportHeight: 768,
		dpr: 1,
	},
	{
		id: "w_vw_sizes_dpr1",
		srcset:
			"https://example.invalid/a.png 400w, https://example.invalid/b.png 800w, https://example.invalid/c.png 1600w",
		sizes: "50vw",
		viewportWidth: 1024,
		viewportHeight: 768,
		dpr: 1,
	},
	{
		id: "w_calc_sizes_dpr1",
		srcset:
			"https://example.invalid/a.png 400w, https://example.invalid/b.png 800w, https://example.invalid/c.png 1600w",
		sizes: "calc(100vw - 50px)",
		viewportWidth: 1024,
		viewportHeight: 768,
		dpr: 1,
	},
	{
		id: "w_media_sizes_dpr1",
		srcset:
			"https://example.invalid/a.png 400w, https://example.invalid/b.png 800w",
		sizes: "(min-width: 600px) 300px, 100px",
		viewportWidth: 1024,
		viewportHeight: 768,
		dpr: 1,
	},
	{
		id: "empty_srcset",
		srcset: "",
		sizes: null,
		viewportWidth: 1024,
		viewportHeight: 768,
		dpr: 1,
	},
	{
		id: "trailing_commas_whitespace",
		srcset:
			", https://example.invalid/a.png 1x ,, https://example.invalid/b.png 2x , ,",
		sizes: null,
		viewportWidth: 1024,
		viewportHeight: 768,
		dpr: 1,
	},
];

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
const results = [];
try {
	for (const row of cases) {
		const context = await browser.newContext({
			viewport: { width: row.viewportWidth, height: row.viewportHeight },
			deviceScaleFactor: row.dpr,
		});
		const page = await context.newPage();
		const sizesAttr =
			row.sizes === null
				? ""
				: ` sizes="${row.sizes.replace(/&/g, "&amp;").replace(/"/g, "&quot;")}"`;
		const srcsetAttr = row.srcset
			.replace(/&/g, "&amp;")
			.replace(/"/g, "&quot;");
		const html = `<!doctype html><html><body><img id="t" srcset="${srcsetAttr}"${sizesAttr}></body></html>`;
		await page.setContent(html, { waitUntil: "load" });
		const chosen = await page.evaluate(() => {
			const img = document.getElementById("t");
			return img.currentSrc || null;
		});
		await context.close();
		results.push({ ...row, chrome: chosen });
	}
} finally {
	await browser.close();
}

const probeBytes = readFileSync(new URL(import.meta.url));
const oracle = {
	browser: `Chrome/${browser.version()}`,
	generator: "scripts/image-srcset-resolution-chrome-control.mjs",
	probeSha256: hash(probeBytes),
	cases: results,
};
writeFileSync(values.out, `${JSON.stringify(oracle, null, 1)}\n`);
console.log(JSON.stringify({ browser: oracle.browser, cases: results.length }));
