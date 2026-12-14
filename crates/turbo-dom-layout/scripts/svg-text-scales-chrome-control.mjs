// Pinned Chrome 158 control for the restricted SVG text geometry profile.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw Error("--chrome, --out and PLAYWRIGHT_CORE required");
const require = createRequire(import.meta.url),
	{ chromium } = require(process.env.PLAYWRIGHT_CORE);
const font = readFileSync(
	new URL(
		"../assets/fonts/liberation-serif/LiberationSerif-Regular.ttf",
		import.meta.url,
	),
);
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const results = [];
	for (const scale of [1, 2]) {
		const context = await browser.newContext({ deviceScaleFactor: scale }),
			page = await context.newPage();
		await page.setContent("<!doctype html><body>");
		results.push(
			await page.evaluate(async (data) => {
				const face = new FontFace("Probe", `url(data:font/ttf;base64,${data})`);
				await face.load();
				document.fonts.add(face);
				const ns = "http://www.w3.org/2000/svg",
					svg = document.createElementNS(ns, "svg"),
					text = document.createElementNS(ns, "text");
				document.body.append(svg);
				svg.append(text);
				const rows = [];
				for (const size of [1, 10, 16, 20, 23, 256, 512])
					for (const value of ["A", "ABC", "AV", "iii"]) {
						text.setAttribute("x", "10");
						text.setAttribute("y", "30");
						text.setAttribute("style", `font-family:Probe;font-size:${size}px`);
						text.textContent = value;
						const chars = [];
						for (let i = 0; i < value.length; i++) {
							const a = text.getStartPositionOfChar(i),
								b = text.getEndPositionOfChar(i),
								r = text.getExtentOfChar(i);
							chars.push([a.x, b.x, r.y, r.width, r.height]);
						}
						rows.push([size, value, text.getComputedTextLength(), chars]);
					}
				return rows;
			}, font.toString("base64")),
		);
		await context.close();
	}
	if (JSON.stringify(results[0]) !== JSON.stringify(results[1]))
		throw Error("device-scale controls differ");
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: browser.version(), deviceScales: [1, 2], fontSha256: createHash("sha256").update(font).digest("hex"), result: results[0] }, null, 2)}\n`,
	);
} finally {
	await browser.close();
}
