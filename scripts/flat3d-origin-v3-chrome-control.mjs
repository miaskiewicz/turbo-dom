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
	for (const outer of [
		"rotateY(60deg)",
		"rotateX(60deg)",
		"rotateY(60deg) rotateX(30deg)",
		"rotate3d(1,2,-3,40deg)",
		"matrix3d(1,0,0,0,0,2,0,0,0,0,3,0,4,5,6,1)",
		"matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,2)",
		"rotateX(0deg)",
	])
		for (const origin of [
			"0 0",
			"50% 50% 20px",
			"right top -10px",
			"top right -10px",
			"bottom left 20px",
		])
			for (const preserve of [false, true])
				for (const ownList of [false, true]) {
					const child = "translateZ(20px)";
					const html = `<!doctype html><style>body{margin:0;background:white}#owner{position:absolute;left:100px;top:60px;width:100px;height:80px;transform:${ownList ? `${outer} ${child}` : outer};transform-origin:${origin};transform-style:${preserve ? "preserve-3d" : "flat"}}#target{position:fixed;left:5px;top:7px;width:40px;height:20px;background:#0000ff;transform:${ownList ? "none" : child};transform-origin:0 0}</style><div id=owner><div id=target></div></div>`;
					await page.setContent(html);
					const rects = await page.evaluate(() =>
						["owner", "target"].map((id) => {
							const r = document.getElementById(id).getBoundingClientRect();
							return [r.x, r.y, r.width, r.height];
						}),
					);
					const png = await page.screenshot();
					const paint = await page.evaluate(
						async (bytes) => {
							const bitmap = await createImageBitmap(
								new Blob([new Uint8Array(bytes)], { type: "image/png" }),
							);
							const canvas = document.createElement("canvas");
							canvas.width = bitmap.width;
							canvas.height = bitmap.height;
							const context = canvas.getContext("2d");
							context.drawImage(bitmap, 0, 0);
							bitmap.close();
							const rgba = context.getImageData(
								0,
								0,
								canvas.width,
								canvas.height,
							).data;
							let x0 = canvas.width,
								y0 = canvas.height,
								x1 = -1,
								y1 = -1,
								count = 0;
							for (let y = 0; y < canvas.height; y++)
								for (let x = 0; x < canvas.width; x++) {
									const i = (y * canvas.width + x) * 4;
									if (rgba[i] < 20 && rgba[i + 1] < 20 && rgba[i + 2] > 235) {
										x0 = Math.min(x0, x);
										y0 = Math.min(y0, y);
										x1 = Math.max(x1, x);
										y1 = Math.max(y1, y);
										count++;
									}
								}
							return {
								blueBounds: [x0, y0, x1 + 1, y1 + 1],
								bluePixels: count,
							};
						},
						[...png],
					);
					const hit = await page.evaluate((rects) => {
						const r = rects[1];
						return (
							document.elementFromPoint(r[0] + r[2] / 2, r[1] + r[3] / 2)?.id ||
							null
						);
					}, rects);
					cases.push({
						outer,
						origin,
						preserve,
						ownList,
						html,
						rects,
						...paint,
						hitAtRectCenter: hit,
						pngSha256: sha(png),
						png: [...png],
					});
				}
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: await browser.version(), chromeExecutableSha256: sha(readFileSync(values.chrome)), collectorSha256: sha(readFileSync(new URL(import.meta.url))), viewport: [320, 240], deviceScaleFactor: 1, launchArgs, cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
