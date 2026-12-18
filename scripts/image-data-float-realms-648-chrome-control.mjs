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
		"crates/turbo-dom-browser-env/src/image_data_float_realms_648_probe.js",
	),
	"utf8",
);
const probeSha256 = createHash("sha256").update(probe).digest("hex");
if (
	probeSha256 !==
	"a9483427a689dbb2453435f7732ba563e194cb13b3f7405f595073b1c23de647"
)
	throw new Error("probe source differs from reviewed hash");
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
try {
	const page = await browser.newPage();
	await page.setContent("<!doctype html><body></body>");
	await page.evaluate(() => {
		const frame = document.createElement("iframe");
		document.body.appendChild(frame);
		const child = frame.contentWindow;
		globalThis.foreignPixels = new child.Uint8ClampedArray([1, 2, 3, 255]);
		globalThis.foreignImage = new child.ImageData(
			new child.Uint8ClampedArray([4, 5, 6, 255]),
			1,
		);
		globalThis.foreignFloat = new child.ImageData(1, 1, {
			pixelFormat: "rgba-float16",
		});
		globalThis.foreignGetter = Object.getOwnPropertyDescriptor(
			child.ImageData.prototype,
			"data",
		).get;
	});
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
