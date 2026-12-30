import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw Error("Pass --chrome, --out and PLAYWRIGHT_CORE");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: launchArgs,
});
try {
	const page = await browser.newPage({
		viewport: { width: 320, height: 240 },
		deviceScaleFactor: 1,
	});
	const cases = [];
	for (const transform of [
		"matrix3d(0,1,0,0,-1,0,0,0,0,0,1,0,3,5,0,1)",
		"matrix(0,1,-1,0,3,5)",
	]) {
		const html = `<!doctype html><style>body{margin:0}#owner{position:absolute;left:100px;top:60px;width:90px;height:70px;transform:${transform};transform-origin:50% 50%;overflow:hidden}#inner{position:absolute;left:10px;top:8px;width:60px;height:40px;transform:translate(7px,5px) rotateZ(90deg);transform-origin:0 0}#target{position:fixed;left:12px;top:9px;width:92px;height:24px;background:red}</style><div id=owner><div id=inner><div id=target></div></div></div>`;
		await page.setContent(html);
		const read = await page.evaluate(() => {
			const rects = Object.fromEntries(
				["owner", "inner", "target"].map((id) => {
					const r = document.getElementById(id).getBoundingClientRect();
					return [id, [r.x, r.y, r.width, r.height]];
				}),
			);
			const points = [];
			for (const x of [
				112, 112.01, 112.49, 112.5, 112.51, 112.99, 113, 113.5, 115,
			])
				for (const y of [54, 54.01, 54.49, 54.5, 54.51, 54.99, 55, 55.5, 57])
					points.push([x, y]);
			return {
				rects,
				points,
				hits: points.map(
					([x, y]) => document.elementFromPoint(x, y)?.id || null,
				),
			};
		});
		cases.push({ transform, html, ...read });
	}
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: await browser.version(), chromeExecutableSha256: sha(readFileSync(values.chrome)), collectorSha256: sha(readFileSync(new URL(import.meta.url))), viewport: [320, 240], deviceScaleFactor: 1, launchArgs, cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
