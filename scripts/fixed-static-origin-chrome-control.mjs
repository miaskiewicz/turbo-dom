import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw Error("Pass --chrome, --out and PLAYWRIGHT_CORE");
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);
const source =
	"crates/turbo-dom-raster/tests/fixtures/fixed-static-origin-inputs-v2.json";
const bytes = readFileSync(source);
const input = JSON.parse(bytes);
const pin = JSON.parse(readFileSync("scripts/agent/chrome-oracle-pin.json"));
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
if (sha(readFileSync(values.chrome)) !== pin.executable_sha256)
	throw Error("Chrome executable differs from pin");
const browser = await chromium.launch({
	executablePath: resolve(values.chrome),
	headless: true,
});
try {
	if ((await browser.version()) !== pin.version)
		throw Error("Chrome version differs");
	const cases = [];
	for (const entry of input.cases) {
		const page = await browser.newPage({
			viewport: { width: input.viewport[0], height: input.viewport[1] },
			deviceScaleFactor: 1,
		});
		try {
			await page.setContent(entry.html);
			await page.evaluate((mutations) => {
				for (const [id, name, value] of mutations)
					document.getElementById(id).style.setProperty(name, value);
			}, entry.mutations ?? []);
			const html = await page.content();
			const rect = await page.locator("#child").evaluate((child) => {
				const r = child.getBoundingClientRect();
				return [r.x, r.y, r.width, r.height];
			});
			const png = await page.screenshot();
			const pixels = await page.evaluate(async (base64) => {
				const bitmap = await createImageBitmap(
					await (await fetch(`data:image/png;base64,${base64}`)).blob(),
				);
				const canvas = document.createElement("canvas");
				canvas.width = bitmap.width;
				canvas.height = bitmap.height;
				const context = canvas.getContext("2d");
				context.drawImage(bitmap, 0, 0);
				const { data } = context.getImageData(
					0,
					0,
					canvas.width,
					canvas.height,
				);
				const bounds = (red, green, blue) => {
					let x0 = canvas.width,
						y0 = canvas.height,
						x1 = -1,
						y1 = -1,
						count = 0;
					for (let y = 0; y < canvas.height; y++)
						for (let x = 0; x < canvas.width; x++) {
							const i = (y * canvas.width + x) * 4;
							if (
								data[i] === red &&
								data[i + 1] === green &&
								data[i + 2] === blue &&
								data[i + 3] === 255
							) {
								x0 = Math.min(x0, x);
								y0 = Math.min(y0, y);
								x1 = Math.max(x1, x);
								y1 = Math.max(y1, y);
								count++;
							}
						}
					return [x0, y0, x1, y1, count];
				};
				bitmap.close();
				return { red: bounds(255, 0, 0), blue: bounds(0, 0, 255) };
			}, png.toString("base64"));
			cases.push({ id: entry.id, html, rect, ...pixels, pngSha256: sha(png) });
		} finally {
			await page.close();
		}
	}
	const wpt = [];
	const wptDirectory =
		"crates/turbo-dom-raster/tests/fixtures/wpt-fixed-origin/";
	const reference = "containing-block-dynamic-1-ref.html";
	const referenceSource = readFileSync(wptDirectory + reference, "utf8");
	const page = await browser.newPage({
		viewport: { width: 400, height: 300 },
		deviceScaleFactor: 1,
	});
	try {
		await page.setContent(referenceSource);
		const referencePng = await page.screenshot();
		for (const name of [
			"transform-containing-block-dynamic-1a.html",
			"transform-containing-block-dynamic-1b.html",
		]) {
			const source = readFileSync(wptDirectory + name, "utf8");
			await page.setContent(source);
			const png = await page.screenshot();
			if (!png.equals(referencePng))
				throw Error(`Original WPT reftest differs: ${name}`);
			wpt.push({
				name,
				sha256: sha(source),
				html: await page.content(),
				reference,
				referenceSha256: sha(referenceSource),
				referenceHtml: referenceSource,
				pngSha256: sha(png),
				pixelMatch: true,
			});
		}
	} finally {
		await page.close();
	}
	writeFileSync(
		values.out,
		`${JSON.stringify({ chromeVersion: pin.version, chromeExecutableSha256: pin.executable_sha256, source, sourceSha256: sha(bytes), collectorSha256: sha(readFileSync(new URL(import.meta.url))), viewport: input.viewport, cases, wptRevision: "e4262470e942d456c363f674c6b5eec749845aca", wpt }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
