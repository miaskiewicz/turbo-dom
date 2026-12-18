import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw new Error("--chrome, --out and PLAYWRIGHT_CORE are required");
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);
const probe = readFileSync(
	new URL(
		"../crates/turbo-dom-browser-env/src/svg_invalid_viewbox_probe.js",
		import.meta.url,
	),
);
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	await page.setContent("<!doctype html><body></body>");
	const result = JSON.parse(
		await page.evaluate((source) => (0, eval)(source), probe.toString("utf8")),
	);
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: browser.version(), probeSha256: createHash("sha256").update(probe).digest("hex"), result }, null, 2)}\n`,
	);
} finally {
	await browser.close();
}
