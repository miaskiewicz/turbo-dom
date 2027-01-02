import { createHash } from "node:crypto";
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
import { resolve } from "node:path";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (
	!values.chrome ||
	!values.out ||
	existsSync(values.out) ||
	!process.env.PLAYWRIGHT_CORE
)
	throw Error("Fresh output, Chrome and Playwright required");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const pin = JSON.parse(readFileSync("scripts/agent/chrome-oracle-pin.json"));
if (sha(readFileSync(values.chrome)) !== pin.executable_sha256)
	throw Error("Chrome pin mismatch");
const fixture = "test/fixtures/abort-ancestry-0812-control.js";
const source = readFileSync(fixture, "utf8");
if (
	sha(source) !==
	"7a5cbecb45067a9f7e51d731d1293fcd10428d4f3fddc7a4d978d545b032130f"
)
	throw Error("Fixture changed");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const launch = {
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
};
const browser = await chromium.launch({
	executablePath: resolve(values.chrome),
	...launch,
});
try {
	if ((await browser.version()) !== pin.version)
		throw Error("Chrome version mismatch");
	const page = await browser.newPage();
	await page.goto("about:blank");
	const result = await page.evaluate(
		`(${source})(AbortSignal,AbortController,EventTarget,Request,fetch,AbortSignal)`,
	);
	writeFileSync(
		values.out,
		`${JSON.stringify({ chromeVersion: pin.version, chromeExecutableSha256: pin.executable_sha256, collectorSha256: sha(readFileSync(new URL(import.meta.url))), fixture, fixtureSha256: sha(source), launch, result }, null, 2)}\n`,
	);
} finally {
	await browser.close();
}
