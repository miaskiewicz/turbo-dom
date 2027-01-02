import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw Error("Pass --chrome, fresh --out and PLAYWRIGHT_CORE");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const pin = JSON.parse(readFileSync("scripts/agent/chrome-oracle-pin.json"));
if (sha(readFileSync(values.chrome)) !== pin.executable_sha256)
	throw Error("Chrome pin differs");
const directory = "crates/turbo-dom-raster/tests/fixtures/wpt-matrix3d/";
const manifestBytes = readFileSync(directory + "manifest.json");
const manifest = JSON.parse(manifestBytes);
for (const [file, record] of Object.entries(manifest.resources))
	if (sha(readFileSync(directory + file)) !== record)
		throw Error("Original WPT hash differs");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
try {
	if (browser.version() !== pin.version) throw Error("Chrome version differs");
	const page = await browser.newPage({
		viewport: { width: 800, height: 600 },
		deviceScaleFactor: 1,
	});
	const requests = [];
	await page.route("**/*", (route) => {
		requests.push(route.request().url());
		return route.abort();
	});
	const resources = {};
	for (const name of Object.keys(manifest.resources)) {
		const html = readFileSync(directory + name, "utf8");
		if (/<script\b|<img\b|@font-face|\burl\(/i.test(html))
			throw Error("Unexpected active/external resource");
		await page.setContent(html);
		const png = await page.screenshot();
		resources[name] = {
			sourceSha256: sha(html),
			pngSha256: sha(png),
			png: [...png],
		};
	}
	const cases = [];
	for (const entry of manifest.cases) {
		const relations = [];
		for (const relation of entry.relations) {
			const result = await page.evaluate(
				async (pngs) => {
					const decode = async (bytes) => {
						const bitmap = await createImageBitmap(
							new Blob([new Uint8Array(bytes)], { type: "image/png" }),
						);
						const canvas = document.createElement("canvas");
						canvas.width = bitmap.width;
						canvas.height = bitmap.height;
						const context = canvas.getContext("2d");
						context.drawImage(bitmap, 0, 0);
						bitmap.close();
						return context.getImageData(0, 0, canvas.width, canvas.height).data;
					};
					const [actual, expected] = await Promise.all(pngs.map(decode));
					let changedPixels = 0,
						maxDifference = 0;
					for (let i = 0; i < actual.length; i += 4) {
						let changed = false;
						for (let c = 0; c < 4; c++) {
							const d = Math.abs(actual[i + c] - expected[i + c]);
							maxDifference = Math.max(maxDifference, d);
							changed ||= d !== 0;
						}
						if (changed) changedPixels++;
					}
					return {
						changedPixels,
						maxDifference,
						comparedPixels: actual.length / 4,
					};
				},
				[resources[entry.source].png, resources[relation.reference].png],
			);
			const fuzzy =
				entry.source === "transform3d-matrix3d-001.html" &&
				relation.relation === "match";
			const equal =
				result.changedPixels <= (fuzzy ? 980 : 0) &&
				result.maxDifference <= (fuzzy ? 100 : 0);
			relations.push({
				...relation,
				...result,
				pass: relation.relation === "match" ? equal : !equal,
			});
		}
		cases.push({ ...entry, relations });
	}
	if (requests.length) throw Error("Unexpected network request");
	writeFileSync(
		values.out,
		`${JSON.stringify({ chromeVersion: pin.version, chromeExecutableSha256: pin.executable_sha256, collectorSha256: sha(readFileSync(new URL(import.meta.url))), manifestSha256: sha(manifestBytes), viewport: [800, 600], deviceScaleFactor: 1, revision: manifest.revision, requests, resources, cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
