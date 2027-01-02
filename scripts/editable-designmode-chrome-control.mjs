import { createHash } from "node:crypto";
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || existsSync(values.out))
	throw Error("Pass --chrome and fresh --out");
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const pin = JSON.parse(
	readFileSync(resolve(root, "scripts/agent/chrome-oracle-pin.json")),
);
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
if (sha(readFileSync(values.chrome)) !== pin.executable_sha256)
	throw Error("Unreviewed Chrome executable");
const require = createRequire(import.meta.url);
if (!process.env.PLAYWRIGHT_CORE)
	throw Error("Set PLAYWRIGHT_CORE to the reviewed local package");
const { chromium } = require(process.env.PLAYWRIGHT_CORE);
const browser = await chromium.launch({
	executablePath: resolve(values.chrome),
	headless: true,
});
try {
	if ((await browser.version()) !== pin.version)
		throw Error("Chrome version mismatch");
	const page = await browser.newPage();
	await page.setContent(
		"<!doctype html><body><span id=target contenteditable=false>x</span>",
	);
	const chromeObserved = await page.evaluate(() => {
		document.designMode = "on";
		return {
			isContentEditable: document.getElementById("target").isContentEditable,
		};
	});
	const report = {
		schema: 1,
		chromeVersion: pin.version,
		chromeExecutableSha256: pin.executable_sha256,
		collector: {
			path: "scripts/editable-designmode-chrome-control.mjs",
			sha256: sha(readFileSync(fileURLToPath(import.meta.url))),
		},
		controls: [
			{
				id: "designmode-false-descendant",
				test: { kind: "direct", id: "designmode-false-descendant" },
				standardExpected: { isContentEditable: false },
				chromeObserved,
			},
		],
	};
	writeFileSync(resolve(values.out), JSON.stringify(report, null, 2) + "\n");
} finally {
	await browser.close();
}
