import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";

import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw Error("Pass --chrome, --out and PLAYWRIGHT_CORE");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const chrome = values.chrome;
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const probe = "crates/turbo-dom-browser-env/src/screen_realms_probe.js";
const source = readFileSync(probe, "utf8");
const browser = await chromium.launch({
	executablePath: chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	if (browser.version() !== "158.0.8127.88")
		throw Error("Unexpected Chrome version");
	const page = await browser.newPage();
	const result = JSON.parse(await page.evaluate(source));
	writeFileSync(
		values.out,
		JSON.stringify(
			{
				version: browser.version(),
				executableSha256: sha(readFileSync(chrome)),
				probeSha256: sha(source),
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
