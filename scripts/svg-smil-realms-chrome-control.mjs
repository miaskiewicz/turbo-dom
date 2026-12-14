import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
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
		"../crates/turbo-dom-browser-env/src/svg_smil_realms_probe.js",
		import.meta.url,
	),
);
if (
	createHash("sha256").update(probe).digest("hex") !==
	"c90be72e970524b2de3d70cb79e62a3eddb89c07d8c21893e372a1a2662509ff"
)
	throw new Error("SMIL probe differs from reviewed source");
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
try {
	const page = await browser.newPage();
	await page.setContent("<!doctype html><body></body>");
	const result = await page.evaluate(
		(source) => (0, eval)(source),
		probe.toString("utf8"),
	);
	const executableSha256 = createHash("sha256")
		.update(readFileSync(values.chrome))
		.digest("hex");
	const probeSha256 = createHash("sha256").update(probe).digest("hex");
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: `Chrome/${browser.version()}`, executableSha256, probeSha256, result }, null, 2)}\n`,
	);
} finally {
	await browser.close();
}
