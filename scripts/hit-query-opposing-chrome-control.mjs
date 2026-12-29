import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw Error("Pass --chrome and --out");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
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
			viewport: { width: 400, height: 300 },
			deviceScaleFactor: dpr,
		});
		for (const transform of ["none", "rotate(30deg)"])
			for (const axis of ["x", "y"])
				for (const start of [9.75, 10, 10.25]) {
					const html = `<!doctype html><style>body{margin:0}#owner{position:absolute;left:100.25px;top:80.5px;width:${axis === "x" ? 10 : 30}px;height:${axis === "y" ? 10 : 30}px;overflow:hidden;transform:${transform};transform-origin:0 0}#inner{position:absolute;left:${axis === "x" ? start : 0}px;top:${axis === "y" ? start : 0}px;width:30px;height:30px;overflow:hidden}#target{position:absolute;left:-30px;top:-30px;width:90px;height:90px;background:red}</style><div id=owner><div id=inner><div id=target></div></div></div>`;
					await page.setContent(html);
					const result = await page.evaluate(
						({ axis }) => {
							const owner = document.getElementById("owner"),
								style = getComputedStyle(owner);
							const m = new DOMMatrix(
								style.transform === "none" ? undefined : style.transform,
							);
							const points = [];
							for (const delta of [
								-1, -0.75, -0.5, -0.25, 0, 0.25, 0.5, 0.75, 1,
							]) {
								const local =
									axis === "x" ? [10 + delta, 15] : [15, 10 + delta];
								const p = m.transformPoint({ x: local[0], y: local[1] });
								const point = [p.x + 100.25, p.y + 80.5];
								points.push({
									delta,
									point,
									hit: document
										.elementsFromPoint(...point)
										.some((e) => e.id === "target"),
								});
							}
							return {
								points,
								rects: Object.fromEntries(
									["owner", "inner", "target"].map((id) => {
										const r = document
											.getElementById(id)
											.getBoundingClientRect();
										return [id, [r.x, r.y, r.width, r.height]];
									}),
								),
							};
						},
						{ axis },
					);
					cases.push({ dpr, transform, axis, start, html, ...result });
				}
		await page.close();
	}
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: browser.version(), executableSha256: sha(readFileSync(values.chrome)), probeSha256: sha(readFileSync(new URL(import.meta.url))), viewport: [400, 300], args, cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
