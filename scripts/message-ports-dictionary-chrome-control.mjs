import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw new Error("Pass --chrome and --out");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const executable = hash(readFileSync(values.chrome));
if (
	executable !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw new Error("Chrome pin mismatch");
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);
const probe = readFileSync(
	"crates/turbo-dom-browser-env/src/message_ports_dictionary_probe.js",
	"utf8",
);
if (
	hash(probe) !==
	"f310d54967388e3e2ee026cdd6f9219732270953c483083bed30a72745a09957"
)
	throw new Error("Probe pin mismatch");
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
try {
	const version = browser.version();
	if (version !== "158.0.8127.88") throw new Error("Chrome version mismatch");
	const page = await browser.newPage();
	const result = await page.evaluate(probe);
	writeFileSync(
		values.out,
		JSON.stringify(
			{
				browser: `Chrome/${version}`,
				executableSha256: executable,
				probeSha256: hash(probe),
				result,
			},
			null,
			2,
		) + "\n",
	);
} finally {
	await browser.close();
}
