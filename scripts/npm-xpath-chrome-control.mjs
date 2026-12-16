import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw Error("--chrome, --out and PLAYWRIGHT_CORE required");
const pinFile = new URL("./agent/chrome-oracle-pin.json", import.meta.url),
	pinBytes = readFileSync(pinFile),
	pin = JSON.parse(pinBytes);
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
if (hash(readFileSync(values.chrome)) !== pin.executable_sha256)
	throw Error("Chrome executable hash mismatch");
if (
	execFileSync(values.chrome, ["--version"], { encoding: "utf8" }).trim() !==
	`Google Chrome for Testing ${pin.version}`
)
	throw Error("Chrome version mismatch");
const probe = readFileSync(
	new URL("../test/fixtures/npm-xpath-probe.js", import.meta.url),
	"utf8",
);
if (
	hash(probe) !==
	"2a6b7d149921b0b238070612ebe035505b3024b61d5db48ebe53f59962585814"
)
	throw Error("XPath probe source mismatch");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	await page.route("**/*", (route) => route.abort());
	const result = await page.evaluate(
		(source) => (0, eval)(source)(window),
		probe,
	);
	writeFileSync(
		values.out,
		JSON.stringify(
			{
				browser: await browser.version(),
				chromeExecutableSha256: pin.executable_sha256,
				pinSha256: hash(pinBytes),
				v8Revision: pin.v8_revision,
				collectorSha256: hash(readFileSync(new URL(import.meta.url))),
				probeSha256: hash(probe),
				args: ["--use-mock-keychain", "--password-store=basic"],
				result,
			},
			null,
			2,
		) + "\n",
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
