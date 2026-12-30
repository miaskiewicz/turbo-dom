import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const arg = (name) => args[args.indexOf(name) + 1];
if (
	!args.includes("--chrome") ||
	!args.includes("--out") ||
	!process.env.PLAYWRIGHT_CORE
) {
	throw new Error("Pass --chrome PATH, --out PATH, and PLAYWRIGHT_CORE");
}
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: arg("--chrome"),
	headless: true,
	args: launchArgs,
});
try {
	const page = await browser.newPage({
		viewport: { width: 320, height: 240 },
		deviceScaleFactor: 1,
	});
	const cases = [];
	const embedded = "1,0,0,0,0,1,0,0,0,0,1,0,7,9,0,1";
	const transforms = [
		...[
			"1,0,0,0,0,1,0,0,0,0,1,0,3,5,0,1",
			"0,1,0,0,-1,0,0,0,0,0,1,0,3,5,0,1",
			"-1,0,0,0,0,1,0,0,0,0,1,0,3,5,0,1",
			"2,0,0,0,0,1,0,0,0,0,1,0,3,5,0,1",
			"1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1",
		].map((matrix) => `matrix3d(${matrix})`),
		`translate(10px,20px) matrix3d(${embedded})`,
		`matrix3d(${embedded}) translate(10px,20px)`,
		`scale(2) matrix3d(${embedded})`,
		`matrix3d(${embedded}) scale(2)`,
	];
	for (const transform of transforms) {
		for (const origin of ["0 0", "50% 50%"])
			for (const nested of [false, true])
				for (const clip of [false, true]) {
					const owner = `position:absolute;left:100px;top:60px;width:90px;height:70px;background:#99bbdd;transform:${transform};transform-origin:${origin};${clip ? "overflow:hidden" : ""}`;
					const inner =
						"position:absolute;left:10px;top:8px;width:60px;height:40px;transform:translate(7px,5px) rotateZ(90deg);transform-origin:0 0";
					const target =
						"position:fixed;left:12px;top:9px;width:92px;height:24px;background:#ff0000";
					const body = `<div id=unrelated style="position:absolute;left:10px;top:10px;width:12px;height:12px;background:#00ff00"></div><div id=owner style="${owner}">${nested ? `<div id=inner style="${inner}">` : ""}<div id=target style="${target}"></div>${nested ? "</div>" : ""}</div>`;
					const html = `<!doctype html><html><head><style>body{margin:0;background:white}</style></head><body>${body}</body></html>`;
					await page.setContent(html);
					const read = await page.evaluate(() => {
						const rects = Object.fromEntries(
							["owner", "inner", "target", "unrelated"]
								.filter((id) => document.getElementById(id))
								.map((id) => {
									const r = document.getElementById(id).getBoundingClientRect();
									return [id, [r.x, r.y, r.width, r.height]];
								}),
						);
						const points = [];
						for (let y = 10.5; y < 240; y += 20)
							for (let x = 10.5; x < 320; x += 20) points.push([x, y]);
						let targetHits = points.map(
							([x, y]) => document.elementFromPoint(x, y)?.id === "target",
						);
						if (!targetHits.some(Boolean)) {
							const r = document
								.getElementById("target")
								.getBoundingClientRect();
							let found = false;
							for (
								let y = Math.max(0, Math.floor(r.top)) + 0.5;
								y < Math.min(240, r.bottom) && !found;
								y++
							)
								for (
									let x = Math.max(0, Math.floor(r.left)) + 0.5;
									x < Math.min(320, r.right);
									x++
								)
									if (document.elementFromPoint(x, y)?.id === "target") {
										points[0] = [x, y];
										found = true;
										break;
									}
							targetHits = points.map(
								([x, y]) => document.elementFromPoint(x, y)?.id === "target",
							);
						}
						return { rects, points, targetHits };
					});
					const png = Array.from(await page.screenshot());
					cases.push({
						transform,
						origin,
						nested,
						clip,
						owner,
						inner,
						target,
						body,
						html,
						...read,
						png,
					});
				}
	}
	writeFileSync(
		arg("--out"),
		`${JSON.stringify(
			{
				browser: await browser.version(),
				chromeExecutableSha256: createHash("sha256")
					.update(readFileSync(arg("--chrome")))
					.digest("hex"),
				platform: process.platform,
				architecture: process.arch,
				viewport: [320, 240],
				deviceScaleFactor: 1,
				launchArgs,
				probeSha256: createHash("sha256")
					.update(readFileSync(fileURLToPath(import.meta.url)))
					.digest("hex"),
				cases,
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
