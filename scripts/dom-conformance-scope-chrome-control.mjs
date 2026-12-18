import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
import { fileURLToPath } from "node:url";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out)
	throw new Error("Pass --chrome and a new --out path");
const require = createRequire(import.meta.url),
	{ chromium } = require(process.env.PLAYWRIGHT_MODULE || "playwright-core");
const sha = (path) =>
	createHash("sha256").update(readFileSync(path)).digest("hex");
const pin = JSON.parse(
	readFileSync(new URL("./agent/chrome-oracle-pin.json", import.meta.url)),
);
const executableSha = sha(values.chrome);
if (executableSha !== pin.executable_sha256)
	throw new Error("Chrome executable differs from pin");
const probePath = "test/fixtures/dom-conformance-scope-probe.js",
	source = readFileSync(new URL("../" + probePath, import.meta.url), "utf8");
const args = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args,
});
try {
	const version = browser.version();
	if (version !== pin.version)
		throw new Error("Chrome version differs from pin");
	const page = await browser.newPage();
	const surface = await page.evaluate(
		"(" + source.trim().replace(/;$/, "") + ")(globalThis)",
	);
	const output = {
		schema: 1,
		chromeVersion: version,
		chromeExecutableSha256: executableSha,
		collector: {
			path: "scripts/dom-conformance-scope-chrome-control.mjs",
			sha256: sha(fileURLToPath(import.meta.url)),
		},
		probe: {
			path: probePath,
			sha256: sha(new URL("../" + probePath, import.meta.url)),
		},
		launchArgs: args,
		surface,
	};
	writeFileSync(values.out, JSON.stringify(output, null, 2) + "\n", {
		flag: "wx",
	});
} finally {
	await browser.close();
}
