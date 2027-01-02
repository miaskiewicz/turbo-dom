import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw Error("Pass --chrome, --out, PLAYWRIGHT_CORE");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const pin = JSON.parse(readFileSync("scripts/agent/chrome-oracle-pin.json"));
if (sha(readFileSync(values.chrome)) !== pin.executable_sha256)
	throw Error("Chrome hash differs");
const directory = "crates/turbo-dom-raster/tests/fixtures/wpt-flex-basis/";
const manifestBytes = readFileSync(directory + "manifest.json");
const manifest = JSON.parse(manifestBytes);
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
	const requests = [];
	await page.route("**/*", (route) => {
		requests.push(route.request().url());
		return route.abort();
	});
	const cases = [];
	for (const entry of manifest.cases) {
		const html = readFileSync(directory + entry.source, "utf8");
		if (
			sha(html) !== manifest.resources[`css/css-flexbox/${entry.source}`].sha256
		)
			throw Error("Source hash differs");
		await page.setContent(html);
		await page.evaluate(() => document.fonts.ready);
		const geometry = await page.evaluate(() => {
			const rect = (e) => {
				const r = e.getBoundingClientRect();
				return [r.x, r.y, r.width, r.height];
			};
			const container = [...document.body.querySelectorAll("*")].find((e) =>
				["flex", "inline-flex"].includes(getComputedStyle(e).display),
			);
			if (!container) throw Error("Missing actual flex container");
			return {
				contentType: document.contentType,
				doctype: document.doctype?.name,
				compatMode: document.compatMode,
				fontStatus: document.fonts.status,
				direction: getComputedStyle(container).flexDirection,
				container: rect(container),
				children: [...container.children].map((e) => ({
					id: e.id,
					tag: e.localName,
					rect: rect(e),
				})),
				allIds: [...document.body.querySelectorAll("[id]")].map((e) => ({
					id: e.id,
					rect: rect(e),
				})),
			};
		});
		cases.push({ source: entry.source, sourceSha256: sha(html), ...geometry });
	}
	const authoredPath =
		"crates/turbo-dom-layout/tests/fixtures/flex-intrinsic-authored-cases.json";
	const authoredBytes = readFileSync(authoredPath);
	const authored = [];
	for (const entry of JSON.parse(authoredBytes)) {
		await page.setContent(entry.html);
		const geometry = await page.evaluate(() => {
			const rect = (element) => {
				const r = element.getBoundingClientRect();
				return [r.x, r.y, r.width, r.height];
			};
			const container = document.getElementById("g");
			return {
				container: rect(container),
				children: [...container.children].map((element) => ({
					tag: element.localName,
					rect: rect(element),
				})),
			};
		});
		authored.push({ ...entry, htmlSha256: sha(entry.html), ...geometry });
	}

	if (requests.length) throw Error("Unexpected network request");
	writeFileSync(
		values.out,
		JSON.stringify(
			{
				chromeVersion: pin.version,
				chromeExecutableSha256: pin.executable_sha256,
				collectorSha256: sha(readFileSync(new URL(import.meta.url))),
				manifestSha256: sha(manifestBytes),
				viewport: [800, 1200],
				deviceScaleFactor: 1,
				launchArgs,
				requests,
				cases,
				authoredCasesSha256: sha(authoredBytes),
				authored,
			},
			null,
			2,
		) + "\n",
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
