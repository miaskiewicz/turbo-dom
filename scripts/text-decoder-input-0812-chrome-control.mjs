import { createHash } from "node:crypto";
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (
	!values.chrome ||
	!values.out ||
	existsSync(values.out) ||
	!process.env.PLAYWRIGHT_CORE
)
	throw Error("Pass --chrome, fresh --out and PLAYWRIGHT_CORE");
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const pin = JSON.parse(
	readFileSync(resolve(root, "scripts/agent/chrome-oracle-pin.json")),
);
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
if (sha(readFileSync(values.chrome)) !== pin.executable_sha256)
	throw Error("Unreviewed Chrome executable");
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);
const browser = await chromium.launch({
	executablePath: resolve(values.chrome),
	headless: true,
});
try {
	if ((await browser.version()) !== pin.version)
		throw Error("Chrome version mismatch");
	const probePath = resolve(
		root,
		"crates/turbo-dom-browser-env/src/text_decoder_input_0812_probe.js",
	);
	const probe = readFileSync(probePath, "utf8");
	const page = await browser.newPage();
	await page.route("http://localhost/**", (route) =>
		route.fulfill({
			contentType: "text/html",
			headers: {
				"Cross-Origin-Opener-Policy": "same-origin",
				"Cross-Origin-Embedder-Policy": "require-corp",
			},
			body: "<!doctype html><body>",
		}),
	);
	await page.goto("http://localhost/codec-input-control");
	if (!(await page.evaluate(() => crossOriginIsolated)))
		throw Error("Shared buffer control is not isolated");
	let chromeObserved;
	try {
		chromeObserved = JSON.parse(await page.evaluate(probe));
	} finally {
		await page.close();
	}
	const standardExpected = chromeObserved.map((row) =>
		row.name.startsWith("fixed shared")
			? { name: row.name, value: "AB", reads: 1 }
			: row,
	);
	const controls = [
		{
			id: "text-decoder-shared-input",
			test: { kind: "direct", id: "text-decoder-shared-input" },
			chromeObserved: chromeObserved.filter((row) =>
				row.name.includes("shared"),
			),
			standardExpected: standardExpected.filter((row) =>
				row.name.includes("shared"),
			),
		},
	];
	writeFileSync(
		resolve(values.out),
		JSON.stringify(
			{
				schema: 1,
				context:
					"http://localhost/codec-input-control, COOP:same-origin, COEP:require-corp, crossOriginIsolated=true",
				chromeVersion: pin.version,
				chromeExecutableSha256: pin.executable_sha256,
				collector: {
					path: "scripts/text-decoder-input-0812-chrome-control.mjs",
					sha256: sha(readFileSync(fileURLToPath(import.meta.url))),
				},
				probeSha256: sha(readFileSync(probePath)),
				chromeObserved,
				standardExpected,
				controls,
				inputOracleNote:
					"Fixed shared input follows the Encoding Standard AllowSharedBufferSource typedef only in spec mode. The pinned Chrome rejects it. Both modes reject resizable/growable input under Web IDL.",
			},
			null,
			2,
		) + "\n",
	);
} finally {
	await browser.close();
}
