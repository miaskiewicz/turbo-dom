import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw new Error("Pass --chrome and --out");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const args = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args,
});
try {
	const cases = [];
	for (const dpr of [1, 2]) {
		const page = await browser.newPage({
			viewport: { width: 500, height: 400 },
			deviceScaleFactor: dpr,
		});
		for (const transform of [
			"none",
			"matrix(1,0,0,1,0,0)",
			"translate(3px,5px)",
			"translate(3.25px,5.75px)",
			"rotate(90deg)",
			"rotate(30deg)",
			"skewX(20deg)",
			"scale(2)",
			"scale(.5)",
			"scale(-1,1)",
		]) {
			for (const nested of [false, true]) {
				const html = `<!doctype html><style>body{margin:0}#owner{position:absolute;left:150px;top:120px;width:90px;height:70px;transform:${transform};transform-origin:0 0;overflow:hidden}#inner{position:absolute;left:0;top:0;width:90px;height:70px;${nested ? "transform:rotate(90deg);transform-origin:45px 35px;overflow:hidden" : ""}}#target{position:absolute;left:-200px;top:-200px;width:500px;height:500px;background:red}</style><div id=owner><div id=inner><div id=target></div></div></div>`;
				await page.setContent(html);
				const result = await page.evaluate(() => {
					const owner = document.querySelector("#owner");
					const style = getComputedStyle(owner);
					const m = new DOMMatrix(
						style.transform === "none" ? undefined : style.transform,
					);
					const points = [];
					const deltas = [
						-1.01, -1, -0.99, -0.75, -0.51, -0.5, -0.49, -0.01, 0, 0.01, 0.49,
						0.5, 0.99, 1,
					];
					for (const [edge, local] of [
						["left", [0, 35]],
						["right", [90, 35]],
						["top", [45, 0]],
						["bottom", [45, 70]],
						["corner", [0, 0]],
					]) {
						for (const delta of deltas) {
							let [x, y] = local;
							if (edge === "left" || edge === "right" || edge === "corner")
								x += delta;
							if (edge === "top" || edge === "bottom" || edge === "corner")
								y += delta;
							const p = m.transformPoint({ x, y });
							const point = [p.x + 150, p.y + 120];
							points.push({
								edge,
								delta,
								local: [x, y],
								point,
								ids: document
									.elementsFromPoint(...point)
									.map((e) => e.id || e.tagName),
							});
						}
					}
					const rect = owner.getBoundingClientRect();
					return {
						matrix: [m.a, m.b, m.c, m.d, m.e, m.f],
						rect: [rect.x, rect.y, rect.width, rect.height],
						points,
					};
				});
				cases.push({ dpr, transform, nested, html, ...result });
			}
		}
		await page.close();
	}
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: browser.version(), executableSha256: hash(readFileSync(values.chrome)), probeSha256: hash(readFileSync(new URL(import.meta.url))), viewport: [500, 400], args, cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
