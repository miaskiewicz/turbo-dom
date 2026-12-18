import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw Error("Require --chrome, --out and PLAYWRIGHT_CORE");
const probe = readFileSync(
	"crates/turbo-dom-browser-env/src/image_data_constructor_probe.js",
	"utf8",
);
const sha = (x) => createHash("sha256").update(x).digest("hex");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const version = await (await browser.newBrowserCDPSession()).send(
		"Browser.getVersion",
	);
	const page = await browser.newPage();
	const result = await page.evaluate(probe);
	writeFileSync(
		values.out,
		JSON.stringify(
			{
				browser: version.product.replace("HeadlessChrome", "Chrome"),
				v8: version.jsVersion,
				executableSha256: sha(readFileSync(values.chrome)),
				probeSha256: sha(probe),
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
