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
const fixture = "test/fixtures/htmlcollection-own-keys-0812-control.js";
const source = readFileSync(fixture, "utf8");
if (
	sha(source) !==
	"e1958df2776e88c4fa1f6b7ff3d5cba17a4de8e16a340295b73fb59a71568be5"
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
	await page.setContent("<!doctype html><body>");
	const resultJson = await page.evaluate(`(${source})(document)`);
	const result = JSON.parse(resultJson);
	writeFileSync(
		values.out,
		`${JSON.stringify({ schema: 1, collector: { path: "scripts/htmlcollection-own-keys-0812-chrome-control.mjs", sha256: sha(readFileSync(new URL(import.meta.url))) }, chromeVersion: pin.version, chromeExecutableSha256: pin.executable_sha256, collectorSha256: sha(readFileSync(new URL(import.meta.url))), fixture, fixtureSha256: sha(source), launch, result }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
