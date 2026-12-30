// Chrome 158 natural-pixel control for turbo-dom-raster's high-bit AVIF decode
// (`avif` feature, turbo-dom#673): the 10- and 12-bit AVIFs of
// scripts/make_avif_high_bit_fixtures.py (crates/turbo-dom-raster/tests/
// fixtures/images/avif/high-bit) loaded as `<img src="data:…">` and read back
// as straight RGBA through a 2D canvas (natural pixel data). Each case records
// `natural`, Chrome's `rgba` buffer and its `sha256`. Asserted by
// crates/turbo-dom-raster/tests/avif_high_bit_chrome.rs against the raster's
// own AVIF decode under `(in_N + (1 << (N-9))) >> (N-8)` fixed-point scaling.
//
// Usage: node scripts/avif-high-bit-chrome-control.mjs [--chrome PATH] [--out PATH]
//   --chrome defaults to the Playwright-cached Chrome for Testing 158;
//   --out    defaults to crates/turbo-dom-raster/tests/fixtures/avif_high_bit_chrome158.json.
// Needs playwright-core: PLAYWRIGHT_CORE (default: ../turbo-surf/node_modules/playwright-core).
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..");
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
const chromePath =
	values.chrome ||
	join(
		homedir(),
		"Library/Caches/ms-playwright/chromium-1248/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing",
	);
const out = resolve(
	values.out ||
		join(
			repo,
			"crates/turbo-dom-raster/tests/fixtures/avif_high_bit_chrome158.json",
		),
);
const playwrightCore =
	process.env.PLAYWRIGHT_CORE ||
	resolve(repo, "../turbo-surf/node_modules/playwright-core");
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(join(playwrightCore, "package.json")).version;

const DIR = join(
	repo,
	"crates/turbo-dom-raster/tests/fixtures/images/avif/high-bit",
);
const files = readdirSync(DIR)
	.filter((f) => f.endsWith(".avif"))
	.sort();
const sources = files.map((f) => [
	f.replace(/\.avif$/, ""),
	`data:image/avif;base64,${readFileSync(join(DIR, f)).toString("base64")}`,
]);

const html =
	`<!DOCTYPE html><html><head><style>body{margin:0;background:#808080}</style></head><body>` +
	sources
		.map(([id, src]) => `<img id="${id}" src="${src}" decoding="sync">`)
		.join("") +
	`</body></html>`;

const browser = await chromium.launch({
	executablePath: chromePath,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
const version = browser.version();
const page = await browser.newPage({
	viewport: { width: 640, height: 480 },
	deviceScaleFactor: 1,
});
await page.setContent(html, { waitUntil: "load" });
const results = await page.evaluate(async () => {
	const out = [];
	for (const img of document.images) {
		await img.decode();
		const canvas = document.createElement("canvas");
		canvas.width = img.naturalWidth;
		canvas.height = img.naturalHeight;
		const ctx = canvas.getContext("2d", { willReadFrequently: true });
		ctx.clearRect(0, 0, canvas.width, canvas.height);
		ctx.drawImage(img, 0, 0);
		const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
		out.push({
			id: img.id,
			natural: [img.naturalWidth, img.naturalHeight],
			rgba: Array.from(data),
		});
	}
	return out;
});
await browser.close();

const cases = results.map(({ id, natural, rgba }) => ({
	id,
	src: sources.find(([s]) => s === id)[1],
	natural,
	rgba,
	sha256: createHash("sha256").update(Buffer.from(rgba)).digest("hex"),
}));
writeFileSync(
	out,
	`${JSON.stringify(
		{
			generator: "scripts/avif-high-bit-chrome-control.mjs",
			chrome: version,
			playwright_core: playwrightVersion,
			viewport: [640, 480],
			cases,
		},
		null,
		1,
	)}\n`,
);
console.log(`Chrome ${version}: ${cases.length} images -> ${out}`);
for (const c of cases)
	console.log(c.id.padEnd(22), c.natural.join("x"), c.sha256.slice(0, 12));
