import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw new Error("--chrome, --out and PLAYWRIGHT_CORE are required");
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);
const cases = [
	[
		"revert-direction",
		"body{margin:0}#p{direction:rtl}#c{position:absolute;direction:revert;inset-inline-start:0;inline-size:52px;block-size:20px}",
		"<div id=p><div id=c></div></div>",
	],
	[
		"revert-layer-direction",
		"body{margin:0}#p{direction:rtl}#c{position:absolute;direction:revert-layer;inset-inline-start:0;inline-size:52px;block-size:20px}",
		"<div id=p><div id=c></div></div>",
	],
	[
		"inline-layer-rollback",
		"body{margin:0}#p{direction:rtl}#c{position:absolute;direction:ltr;inset-inline-start:0;inline-size:52px;block-size:20px}",
		"<div id=p><div id=c style='direction:revert-layer'></div></div>",
	],
	[
		"inline-size-layer-rollback",
		"body{margin:0}#c{width:80px;height:20px}",
		"<div id=c style='inline-size:revert-layer'></div>",
	],
	[
		"inline-inset-layer-rollback",
		"body{margin:0}#c{position:absolute;left:13px;width:20px;height:20px}",
		"<div id=c style='inset-inline-start:revert-layer'></div>",
	],
];
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage({
		viewport: { width: 400, height: 220 },
		deviceScaleFactor: 1,
	});
	const result = [];
	for (const [id, css, body] of cases) {
		const html = `<!doctype html><style>${css}</style>${body}`;
		await page.setContent(html);
		const data = await page.locator("#c").evaluate((el) => {
			const rect = el.getBoundingClientRect();
			const style = getComputedStyle(el);
			return {
				rect: [rect.x, rect.y, rect.width, rect.height],
				inlineSize: style.inlineSize,
				width: style.width,
			};
		});
		result.push({ id, html, css, ...data });
	}
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: browser.version(),
				probeSha256: createHash("sha256")
					.update(readFileSync(fileURLToPath(import.meta.url)))
					.digest("hex"),
				cases: result,
			},
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
