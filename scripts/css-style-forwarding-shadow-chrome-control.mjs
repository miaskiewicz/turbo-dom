import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out)
	throw new Error("--chrome and --out are required");
const require = createRequire(import.meta.url);
const { chromium } = require(
	process.env.PLAYWRIGHT_CORE ||
		resolve(repo, "../turbo-surf/node_modules/playwright-core"),
);
const probe = readFileSync(
	join(
		repo,
		"crates/turbo-dom-browser-env/src/css_style_forwarding_shadow_probe.js",
	),
	"utf8",
);
const probeSha256 = createHash("sha256").update(probe).digest("hex");
if (
	probeSha256 !==
	"dc9b3959978468587197873e1dc5435814430924d1f004c5852b97fe131692e2"
)
	throw new Error("probe source differs from reviewed hash");
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
try {
	const page = await browser.newPage();
	const control = {
		browser: `Chrome/${browser.version()}`,
		executableSha256: createHash("sha256")
			.update(readFileSync(values.chrome))
			.digest("hex"),
		probeSha256,
		result: await page.evaluate(probe),
	};
	writeFileSync(resolve(values.out), `${JSON.stringify(control, null, 2)}\n`);
} finally {
	await browser.close();
}
