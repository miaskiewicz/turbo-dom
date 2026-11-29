// Canonical desktop Chrome navigator identity for a pinned launch environment.
// Consumer-specific UA overrides are compared separately from this browser control.

import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out)
	throw Error("Pass --chrome and --out; never overwrite an old control");
const require = createRequire(import.meta.url);
const playwrightCore =
	process.env.PLAYWRIGHT_CORE || resolve(repo, "node_modules/playwright-core");
const { chromium } = require(playwrightCore);
const playwrightVersion = require(
	resolve(playwrightCore, "package.json"),
).version;

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const context = await browser.newContext({
		viewport: { width: 1280, height: 720 },
		deviceScaleFactor: 1,
		locale: "en-US",
		timezoneId: "UTC",
	});
	const page = await context.newPage();
	let requestHeaders;
	await page.route("http://127.0.0.1/oracle", async (route) => {
		requestHeaders = await route.request().allHeaders();
		await route.fulfill({
			status: 200,
			contentType: "text/html",
			body: "<!doctype html><title>Chrome UA oracle</title>",
		});
	});
	await page.goto("http://127.0.0.1/oracle");
	const navigatorProfile = await page.evaluate(async () => {
		const nav = navigator;
		const userAgentData = nav.userAgentData;
		const highEntropy = userAgentData
			? await userAgentData.getHighEntropyValues([
					"architecture",
					"bitness",
					"fullVersionList",
					"model",
					"platformVersion",
					"uaFullVersion",
				])
			: null;
		return {
			userAgent: nav.userAgent,
			appVersion: nav.appVersion,
			platform: nav.platform,
			vendor: nav.vendor,
			product: nav.product,
			language: nav.language,
			languages: [...nav.languages],
			hardwareConcurrency: nav.hardwareConcurrency,
			deviceMemory: nav.deviceMemory ?? null,
			maxTouchPoints: nav.maxTouchPoints,
			webdriver: nav.webdriver,
			cookieEnabled: nav.cookieEnabled,
			doNotTrack: nav.doNotTrack,
			userAgentData: userAgentData
				? {
						brands: userAgentData.brands,
						mobile: userAgentData.mobile,
						platform: userAgentData.platform,
						highEntropy,
					}
				: null,
			ownKeys: Object.getOwnPropertyNames(nav),
			prototypeKeys: Object.getOwnPropertyNames(Navigator.prototype),
		};
	});
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				generator: "scripts/navigator-profile-chrome-control.mjs",
				chrome: browser.version(),
				playwright_core: playwrightVersion,
				context: {
					viewport: { width: 1280, height: 720 },
					deviceScaleFactor: 1,
					locale: "en-US",
					timezoneId: "UTC",
					headless: true,
					url: "http://127.0.0.1/oracle",
				},
				requestHeaders,
				navigator: navigatorProfile,
			},
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
