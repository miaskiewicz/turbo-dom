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
	const results = [];
	for (const name of ["range_serialization_0812_probe.js"]) {
		const probePath = resolve(root, "crates/turbo-dom-browser-env/src", name),
			probe = readFileSync(probePath, "utf8");
		const page = await browser.newPage();
		try {
			await page.setContent("<!doctype html><body>");
			results.push({
				probe: name,
				sha256: sha(readFileSync(probePath)),
				result: JSON.parse(await page.evaluate(probe)),
			});
		} finally {
			await page.close();
		}
	}
	writeFileSync(
		resolve(values.out),
		JSON.stringify(
			{
				schema: 1,
				chromeVersion: pin.version,
				chromeExecutableSha256: pin.executable_sha256,
				collector: {
					path: "scripts/range-profile-0812-chrome-control.mjs",
					sha256: sha(readFileSync(fileURLToPath(import.meta.url))),
				},
				results,
				controls: [
					{
						id: "range-value-serialization",
						test: { kind: "direct", id: "range-value-serialization" },
						standardExpected: "0.30000000000000004",
						chromeObserved: results[0].result.find(
							(row) => row.attrs.value === "0.30000000000000004",
						).value,
					},
				],
			},
			null,
			2,
		) + "\n",
	);
} finally {
	await browser.close();
}
