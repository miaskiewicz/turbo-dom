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
const directory = "crates/turbo-dom-raster/tests/fixtures/wpt-flex-basis/";
const manifestBytes = readFileSync(directory + "manifest.json");
const manifest = JSON.parse(manifestBytes);
for (const [file, record] of Object.entries(manifest.resources))
	if (sha(readFileSync(directory + file.split("/").at(-1))) !== record.sha256)
		throw Error("Original WPT hash differs");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: launchArgs,
});
try {
	if (browser.version() !== pin.version) throw Error("Chrome version differs");
	const page = await browser.newPage({
		viewport: { width: 800, height: 1200 },
		deviceScaleFactor: 1,
	});
	const cdp = await page.context().newCDPSession(page);
	await cdp.send("DOM.enable");
	await cdp.send("CSS.enable");
	const fontEvidence = async () => {
		const ready = await page.evaluate(async () => {
			await document.fonts.ready;
			return {
				status: document.fonts.status,
				faces: document.fonts.size,
				contentType: document.contentType,
				compatMode: document.compatMode,
				doctype: document.doctype?.name || null,
			};
		});
		const { root } = await cdp.send("DOM.getDocument");
		const { nodeIds } = await cdp.send("DOM.querySelectorAll", {
			nodeId: root.nodeId,
			selector: "p, span",
		});
		const fonts = [];
		for (const nodeId of nodeIds)
			fonts.push(
				(await cdp.send("CSS.getPlatformFontsForNode", { nodeId })).fonts,
			);
		return { ...ready, platformFontsByTextElement: fonts };
	};

	const requests = [];
	const fixtures = new Map();
	await page.route("**/*", (route) => {
		const url = route.request().url();
		const fixture = fixtures.get(url);
		if (!fixture) {
			requests.push(url);
			return route.abort();
		}
		return route.fulfill(fixture);
	});
	const cases = [];
	for (const entry of manifest.cases) {
		const source = readFileSync(directory + entry.source, "utf8"),
			reference = readFileSync(directory + entry.reference, "utf8");
		if (/<script\b|<img\b|@font-face|\burl\(/i.test(source + reference))
			throw Error("Unexpected active/external resource");
		const referenceUrl = "https://wpt674.invalid/" + entry.reference;
		const sourceUrl = "https://wpt674.invalid/" + entry.source;
		fixtures.set(referenceUrl, {
			contentType: entry.reference.endsWith(".xht")
				? "application/xhtml+xml"
				: "text/html",
			body: reference,
		});
		fixtures.set(sourceUrl, { contentType: "text/html", body: source });
		await page.goto(referenceUrl);
		const referenceContentType = await page.evaluate(
			() => document.contentType,
		);
		if (
			referenceContentType !==
			(entry.reference.endsWith(".xht") ? "application/xhtml+xml" : "text/html")
		)
			throw Error("Reference MIME differs");
		const referenceFonts = await fontEvidence();
		const expected = await page.screenshot();
		await page.goto(sourceUrl);
		const sourceContentType = await page.evaluate(() => document.contentType);
		if (sourceContentType !== "text/html") throw Error("Source MIME differs");
		const sourceFonts = await fontEvidence();
		const actual = await page.screenshot();
		const result = await page.evaluate(
			async (pngs) => {
				const decode = async (base64) => {
					const bitmap = await createImageBitmap(
						await (await fetch(`data:image/png;base64,${base64}`)).blob(),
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
				let changedPixels = 0;
				for (let i = 0; i < actual.length; i += 4)
					if (
						[0, 1, 2, 3].some(
							(channel) => actual[i + channel] !== expected[i + channel],
						)
					)
						changedPixels++;
				return { changedPixels, comparedPixels: actual.length / 4 };
			},
			[actual.toString("base64"), expected.toString("base64")],
		);
		cases.push({
			...entry,
			referenceContentType,
			referenceFonts,
			sourceFonts,
			sourceContentType,
			sourceSha256: sha(source),
			referenceSha256: sha(reference),
			...result,
			pass: result.changedPixels === 0,
			sourcePngSha256: sha(actual),
			referencePngSha256: sha(expected),
			sourcePng: [...actual],
			referencePng: [...expected],
		});
	}
	if (requests.length) throw Error("Unexpected network request");
	writeFileSync(
		values.out,
		`${JSON.stringify({ chromeVersion: pin.version, chromeExecutableSha256: pin.executable_sha256, collectorSha256: sha(readFileSync(new URL(import.meta.url))), manifestSha256: sha(manifestBytes), viewport: [800, 1200], deviceScaleFactor: 1, revision: manifest.revision, requests, launchArgs, cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
