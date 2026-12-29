import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw Error("Pass --chrome, --out and PLAYWRIGHT_CORE");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const pin = JSON.parse(
	readFileSync(new URL("agent/chrome-oracle-pin.json", import.meta.url)),
);
if (sha(readFileSync(values.chrome)) !== pin.executable_sha256)
	throw Error("Chrome executable hash mismatch");
const root = new URL(
	"../crates/turbo-dom-browser-env/tests/fixtures/scripting-options/",
	import.meta.url,
);
const source = "domparsing/DOMParser-parseFromString-html.html";
const hashes = {
	[source]: "2182f12266e5bafb2e1dacbd649b1bc067deab5c3a65b6bd9ae6e2e90c071e85",
	"resources/testharness.js":
		"7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
	"resources/testharnessreport.js":
		"3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae",
};
const resources = new Map(
	Object.entries(hashes).map(([name, expected]) => {
		const bytes = readFileSync(new URL(name, root));
		if (sha(bytes) !== expected)
			throw Error(`Original resource hash mismatch: ${name}`);
		return [
			`https://issue696.invalid/${name}`,
			{ name, bytes, sha256: expected },
		];
	}),
);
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
	if (browser.version() !== pin.version) throw Error("Chrome version mismatch");
	const context = await browser.newContext({
		viewport: { width: 800, height: 600 },
		deviceScaleFactor: 1,
	});
	const requests = [];
	await context.route("**/*", (route) => {
		const url = route.request().url();
		const resource = resources.get(url);
		requests.push({
			url,
			method: route.request().method(),
			action: resource ? "fulfilled-original" : "blocked",
			sourceSha256: resource?.sha256 ?? null,
		});
		return resource
			? route.fulfill({
					status: 200,
					contentType: resource.name.endsWith(".html")
						? "text/html"
						: "text/javascript",
					body: resource.bytes,
				})
			: route.abort();
	});
	const page = await context.newPage();
	await page.addInitScript(() => {
		globalThis.__issue696Wpt = { result: null };
		// This is the original harness's supported same-window completion hook.
		globalThis.completion_callback = (tests, status) => {
			globalThis.__issue696Wpt.result = {
				complete: { status: status.status, message: status.message },
				tests: tests.map((test) => ({
					name: test.name,
					status: test.status,
					message: test.message,
				})),
				contentType: document.contentType,
				compatMode: document.compatMode,
			};
		};
	});
	const errors = [];
	page.on("pageerror", (error) => errors.push(error.message));
	await page.goto(`https://issue696.invalid/${source}`, {
		waitUntil: "load",
		timeout: 15000,
	});
	let failure = null;
	let result = null;
	try {
		await page.waitForFunction(
			() => globalThis.__issue696Wpt.result !== null,
			undefined,
			{ timeout: 10000 },
		);
		result = await page.evaluate(() => globalThis.__issue696Wpt.result);
	} catch (error) {
		failure = String(error);
	}
	const observation = await page.evaluate(() => ({
		readyState: document.readyState,
		completionCallbackType: typeof globalThis.completion_callback,
		harnessCallbackType: typeof globalThis.add_completion_callback,
		observed: globalThis.__issue696Wpt,
		bodyText: document.body?.textContent ?? null,
	}));
	writeFileSync(
		values.out,
		`${JSON.stringify({ schema: 1, scope: "Exact original WPT in independent Chrome; no native pass or rewritten expectations", revision: "e4262470e942d456c363f674c6b5eec749845aca", source, chromeVersion: browser.version(), chromeExecutableSha256: pin.executable_sha256, collectorSha256: sha(readFileSync(import.meta.filename)), resources: hashes, launchArgs, requests, errors, captureStatus: failure ? "observer-timeout" : "complete", failure, observation, result }, null, 2)}\n`,
		{ flag: "wx" },
	);
	await context.close();
	if (failure) throw Error(failure);
} finally {
	await browser.close();
}
