import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { resolve, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";
import { createHash } from "node:crypto";
const args = Object.fromEntries(
	process.argv
		.slice(2)
		.reduce(
			(pairs, value, index, all) =>
				index % 2 ? pairs : [...pairs, [value, all[index + 1]]],
			[],
		),
);
if (!args["--chrome"] || !args["--out"] || !process.env.PLAYWRIGHT_CORE)
	throw Error("Require --chrome PATH --out NEW_FILE and PLAYWRIGHT_CORE");
const set = args["--case-set"] || "main";
if (!["main", "boundaries"].includes(set))
	throw Error("case-set must be main or boundaries");
const out = resolve(args["--out"]);
if (existsSync(out)) throw Error("Refusing to overwrite an existing control");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const executablePath = resolve(args["--chrome"]);
const executableSha256 = sha(readFileSync(executablePath));
if (
	executableSha256 !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw Error("Unreviewed Chrome executable");
const metadataUrl =
	"https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions.json";
const response = await fetch(metadataUrl);
if (!response.ok) throw Error("Official metadata unavailable");
const metadata = await response.json();
if (metadata.channels.Stable.version !== "158.0.8127.88")
	throw Error("Reviewed Chrome is no longer the official current Stable");
const require = createRequire(import.meta.url);
const { chromium } = require(resolve(process.env.PLAYWRIGHT_CORE));
const browser = await chromium.launch({
	executablePath,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const version = await (await browser.newBrowserCDPSession()).send(
		"Browser.getVersion",
	);
	if (
		browser.version() !== metadata.channels.Stable.version ||
		!version.jsVersion.startsWith("15.8.62.31")
	)
		throw Error("Unexpected browser/V8 identity");
	const page = await browser.newPage();
	await page.route("https://example.com/**", (r) =>
		r.fulfill({
			contentType: "text/html",
			body: "<!doctype html><html><head></head><body></body></html>",
		}),
	);
	await page.goto("https://example.com/shop/list");
	const probePath = join(
		dirname(fileURLToPath(import.meta.url)),
		set === "main" ? "probe.js" : "probe-extra.js",
	);
	const source = readFileSync(probePath, "utf8");
	const rows = await page.evaluate(source);
	const result = {
		browser: browser.version(),
		v8: version.jsVersion,
		executableSha256,
		probeSha256: sha(Buffer.from(source)),
		collectorSha256: sha(readFileSync(fileURLToPath(import.meta.url))),
		officialStableMetadata: {
			url: metadataUrl,
			timestamp: metadata.timestamp,
			channel: metadata.channels.Stable,
		},
		caseSet: set,
		rows,
	};
	writeFileSync(out, JSON.stringify(result, null, 2) + "\n", { flag: "wx" });
	console.log(
		JSON.stringify({
			version: result.browser,
			cases: rows.length,
			probeSha256: result.probeSha256,
			out,
		}),
	);
} finally {
	await browser.close();
}
