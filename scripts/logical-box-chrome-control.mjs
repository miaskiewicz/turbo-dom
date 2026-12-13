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
		"uppercase-flow",
		"body{margin:0}#p{writing-mode:VERTICAL-RL}#c{inline-size:52px;block-size:20px}",
		"<div id=p><div id=c></div></div>",
	],
	[
		"invalid-flow",
		"body{margin:0}#p{writing-mode:vertical-rl;writing-mode:bogus}#c{inline-size:52px;block-size:20px}",
		"<div id=p><div id=c></div></div>",
	],
	[
		"invalid-substitution",
		"body{margin:0}#p{writing-mode:vertical-rl;direction:rtl}#c{writing-mode:var(--missing);direction:var(--missing);inline-size:52px;block-size:20px}",
		"<div id=p><div id=c></div></div>",
	],
	[
		"inherit-em",
		"body{margin:0}#p{font-size:10px;inline-size:10em}#c{font-size:20px;inline-size:inherit;height:10px}",
		"<div id=p><div id=c></div></div>",
	],
	[
		"cascade-order",
		"body{margin:0}#c{inline-size:52px;width:40px;height:20px}",
		"<div id=c></div>",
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
